use super::*;

impl DockArea {
    /// The area's own bounds, recorded each frame. Dock resizing measures
    /// against it.
    pub fn bounds(&self) -> Bounds<Pixels> {
        self.bounds
    }

    /// The tree for one region, or `None` for a dock that does not exist.
    ///
    /// The `Option` is in the signature rather than hidden behind a panic
    /// because a dock is genuinely optional — it is `Option<DockState>` in the
    /// persisted schema — and there is no borrowable empty tree to hand back
    /// for one that is absent.
    pub fn layout(&self, placement: DockPlacement) -> Option<&PaneTree> {
        match placement {
            DockPlacement::Center => Some(&self.center),
            _ => self.docks.get(&placement).map(|pane| &pane.tree),
        }
    }
}

impl DockArea {
    /// The dock's size along its axis.
    pub fn dock_size(&self, placement: DockPlacement) -> Option<Pixels> {
        self.docks.get(&placement).map(|pane| pane.dock.size())
    }

    pub fn set_dock_size(
        &mut self,
        placement: DockPlacement,
        size: Pixels,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(pane) = self.docks.get_mut(&placement) {
            let previous = pane.dock.size();
            pane.dock.set_size(size);
            if pane.dock.size() == previous {
                return;
            }
            cx.notify();
            cx.emit(DockEvent::LayoutChanged);
        }
    }
}

impl DockArea {
    /// Move a panel to a new home. The panel never leaves the dock, so it is
    /// never told it was removed.
    pub fn move_panel(
        &mut self,
        panel: PanelId,
        target: InsertTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A panel this area does not own (e.g. dropped from a nested dock) has
        // no backing entity here; inserting it would strand a ghost tab.
        if self.panel(panel).is_none() {
            return;
        }
        let Some(destination) = self.placement_of_node(target_node(&target)) else {
            return;
        };
        let source = self.placement_of_panel(panel);

        // A split target divides an existing slot, so the tree needs real
        // pixels to divide.
        if matches!(target, InsertTarget::Split { .. }) {
            self.adopt_measured_sizes(destination, cx);
        }

        // Read what the source group last told the panel *before* the edit,
        // so the destination can be seeded with it. Without this a panel
        // dragged between groups while displayed is told `true` twice.
        let was_active = self
            .layout(source.unwrap_or(destination))
            .and_then(|tree| tree.find_panel_node(panel))
            .and_then(|node| self.groups.get(&node))
            .and_then(|cached| cached.entity.read(cx).last_notified_active(panel));

        let changed = match source {
            Some(source) if source == destination => {
                let Some(tree) = self.tree_mut(destination) else {
                    return;
                };
                tree.move_panel(panel, target).changed()
            }
            source => {
                // Across trees a move is a detach plus an insert. The detach's
                // `removed_panels` is deliberately dropped on the floor: the
                // panel is still in the dock, so it must not hear `on_removed`.
                //
                // Both halves are committed on, not just the insert. A target
                // whose node kind does not match the insert is a silent no-op
                // in `apply_insert`, and committing on the insert alone would
                // early-return with the panel already gone from the source —
                // stranded in `self.panels`, belonging to no tree, for the
                // next reconcile to prune and destroy.
                let detached = source
                    .and_then(|source| self.tree_mut(source))
                    .is_some_and(|tree| tree.remove_panel(panel).changed());
                let Some(tree) = self.tree_mut(destination) else {
                    return;
                };
                let inserted = tree.insert_panel(panel, target).changed();
                detached || inserted
            }
        };

        self.commit_changed(changed, window, cx);

        if let Some(active) = was_active {
            if let Some(cached) = self
                .layout(destination)
                .and_then(|tree| tree.find_panel_node(panel))
                .and_then(|node| self.groups.get(&node))
            {
                let group = cached.entity.clone();
                group.update(cx, |group, _| group.seed_active(panel, active));
            }
        }
    }

    /// Display `panel` in the tab group that holds it, wherever that is.
    ///
    /// A host that is handed a file already open, or restores the tab a
    /// layout recorded as active, wants that tab shown where it sits.
    /// [`Self::move_panel`] with `activate` would also move it, and the group
    /// entities are the dock's own, so this is the one way to select a panel
    /// by identity. Nothing happens for a panel the dock does not hold, or
    /// one already displayed.
    pub fn select_panel(&mut self, panel: PanelId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(placement) = self.placement_of_panel(panel) else {
            return;
        };
        let Some(tree) = self.tree_mut(placement) else {
            return;
        };
        let Some(node) = tree.find_panel_node(panel) else {
            return;
        };
        let ix = tree.find_node(node).and_then(|node| match node.kind() {
            PaneRef::Tabs { panels, .. } => panels.iter().position(|held| *held == panel),
            PaneRef::Split { .. } => None,
        });
        let Some(ix) = ix else {
            return;
        };
        let result = tree.set_active(node, ix);
        self.commit(result, window, cx);
    }

    /// Replace the slot sizes of the split at `node` in place.
    pub fn set_split_sizes(
        &mut self,
        node: NodeId,
        sizes: Vec<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(placement) = self.placement_of_node(node) else {
            return;
        };
        let Some(tree) = self.tree_mut(placement) else {
            return;
        };
        let result = tree.set_sizes(node, sizes.into_iter().map(Some).collect());
        self.commit(result, window, cx);
    }
}

impl DockArea {
    pub(super) fn resolve_sizes(&self, node: &mut PaneNode, cx: &App) {
        let measured = self
            .splits
            .get(&node.id())
            .map(|cached| cached.entity.read(cx).sizes().clone())
            .unwrap_or_default();

        let NodeKind::Split {
            children, sizes, ..
        } = node.kind_mut()
        else {
            return;
        };

        for (ix, size) in sizes.iter_mut().enumerate() {
            // A slot already holding zero is exactly as unsafe as an absent
            // one: it is the same byte in the file and the same zero-pixel
            // panel in an older build. So both the measurement and the stored
            // value have to clear zero before they can be written.
            let on_screen = measured.get(ix).copied().filter(|size| *size > px(0.));
            let stored = (*size).filter(|size| *size > px(0.));
            *size = Some(on_screen.or(stored).unwrap_or(PANEL_MIN_SIZE));
        }

        for child in children.iter_mut() {
            self.resolve_sizes(child, cx);
        }
    }
}

/// Region lookup.
impl DockArea {
    /// Feed every split's measured size back into the tree before an edit
    /// that has to divide space.
    ///
    /// Done here rather than continuously: the tree is the record of what the
    /// user arranged, and rewriting it on every layout pass would let a
    /// transient window size become the stored layout.
    pub(super) fn adopt_measured_sizes(&mut self, placement: DockPlacement, cx: &App) {
        let measured: HashMap<NodeId, Vec<Pixels>> = self
            .splits
            .iter()
            // Only splits that have actually been laid out. A split created
            // earlier in this same edit has a zero container and its `sizes`
            // are whatever `insert_panel` left behind — adopting those would
            // freeze a placeholder ratio into the tree, and every later edit
            // would divide space according to it.
            .filter(|(_, cached)| cached.entity.read(cx).container_size() > Pixels::ZERO)
            .map(|(node, cached)| (*node, cached.entity.read(cx).sizes().clone()))
            .collect();

        if let Some(tree) = self.tree_mut(placement) {
            tree.adopt_measured_sizes(&measured);
        }
    }

    /// Resize one dock from a pointer position, clamped so neither this dock
    /// nor the one opposite is squeezed below its minimum.
    ///
    /// A collapsible bottom dock is the exception: it follows the pointer
    /// below the minimum down to its closed strip, so closing it by drag is
    /// one continuous motion. That size is only shown, and
    /// [`Self::end_dock_resize`] settles it on release.
    pub(super) fn resize_dock(
        &mut self,
        placement: DockPlacement,
        pointer: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let opposite = match placement {
            DockPlacement::Left => self.dock_size(DockPlacement::Right),
            DockPlacement::Right => self.dock_size(DockPlacement::Left),
            _ => None,
        };
        // Sizing reads the pointer against the edge the dock physically sits on.
        let sizing = DockSizing::new(placement.physical(crate::LayoutDirection::global(cx)))
            .with_area_bounds(self.bounds)
            .with_opposite_dock_size(opposite.unwrap_or(px(0.)));
        let size = sizing
            .size_from_pointer(pointer)
            .min(sizing.clamp(Pixels::MAX));

        let strip = self.renderer.closed_dock_extent(placement);
        let Some(pane) = self.docks.get_mut(&placement) else {
            return;
        };
        let was_open = pane.dock.is_open();
        if placement == DockPlacement::Bottom && pane.dock.is_collapsible() && size < PANEL_MIN_SIZE
        {
            pane.dock.set_open(size > strip);
            pane.dock.set_live_size(Some(size.max(strip)));
        } else {
            pane.dock.set_open(true);
            pane.dock.set_live_size(None);
            pane.dock.set_size(size);
        }
        if pane.dock.is_open() != was_open {
            self.reconcile(window, cx);
        }
        cx.notify();
    }

    /// Settle a drag that ended below the minimum: nearer the closed strip it
    /// closes, nearer the minimum it opens at the minimum.
    pub(super) fn end_dock_resize(
        &mut self,
        placement: DockPlacement,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let strip = self.renderer.closed_dock_extent(placement);
        let Some(pane) = self.docks.get_mut(&placement) else {
            return;
        };
        let Some(size) = pane.dock.live_size() else {
            return;
        };
        pane.dock.set_live_size(None);

        let open = size >= (strip + PANEL_MIN_SIZE) / 2.;
        if open {
            pane.dock.set_size(PANEL_MIN_SIZE);
        }
        if pane.dock.is_open() != open {
            pane.dock.set_open(open);
            self.reconcile(window, cx);
        }
        cx.notify();
    }
}

impl DockContext {
    /// The dock's extent along its own axis: width for left/right, height for
    /// bottom.
    pub fn size(&self) -> Pixels {
        self.size
    }

    /// Resize from a pointer position in window coordinates. Base clamps it
    /// against the area bounds and the opposite dock.
    pub fn resize_to(&self, pointer: Point<Pixels>, window: &mut Window, cx: &mut App) {
        (self.on_resize)(pointer, window, cx);
    }

    /// End a resize started with [`Self::resize_to`]. A bottom dock dragged
    /// below its minimum snaps shut or to the minimum, whichever is nearer.
    pub fn end_resize(&self, window: &mut Window, cx: &mut App) {
        (self.on_resize_end)(window, cx);
    }
}
