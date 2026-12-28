use super::*;

impl IntoElement for Probe {
    type Element = Self;
    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for Probe {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, AnyElement) {
        let mut child = self.child.take().unwrap();
        (child.request_layout(window, cx), child)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        child: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(sink) = self.sink.take() {
            editor_seam::with_sink(sink, || child.prepaint(window, cx));
            return;
        }
        let decorations = std::mem::take(&mut self.decorations);
        let (_, geometries) = collect_leaf_geometry(decorations, || child.prepaint(window, cx));
        *self.out.borrow_mut() = geometries;
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        child: &mut AnyElement,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        child.paint(window, cx);
    }
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rcx = self
            .render_context
            .clone()
            .unwrap_or_else(|| RenderContext::from_app(cx))
            .with_markdown_extensions(self.extensions.clone())
            .with_body_font_size(px(16.));
        let refs: Vec<&BlockNode> = self.blocks.iter().collect();
        let children: Vec<AnyElement> = refs
            .iter()
            .enumerate()
            .map(|(ix, block)| {
                let flow = FlowPosition::at(&refs, ix, ix + 1 == refs.len());
                block.render(ix, flow, &rcx, window, cx)
            })
            .collect();
        Probe {
            child: Some(div().w(self.width).children(children).into_any_element()),
            decorations: self.decorations.clone(),
            out: self.out.clone(),
            sink: self.sink.clone(),
        }
    }
}
