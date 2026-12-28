use super::*;

impl TestComboboxEventCollector {
    pub(super) fn new(
        state: &Entity<ComboboxState<SearchableVec<&'static str>>>,
        cx: &mut Context<Self>,
    ) -> Self {
        let event_count = Rc::new(Cell::new(0));
        let event_count_for_subscription = event_count.clone();
        let _subscription = cx.subscribe(
            state,
            move |_, _, _: &ComboboxEvent<SearchableVec<&'static str>>, _| {
                event_count_for_subscription.set(event_count_for_subscription.get() + 1);
            },
        );

        Self {
            event_count,
            _subscription,
        }
    }
}

impl SearchableListDelegate for VetoDelegate {
    type Item = &'static str;

    fn items_count(&self, section: usize) -> usize {
        self.0.items_count(section)
    }

    fn item(&self, ix: IndexPath) -> Option<&&'static str> {
        self.0.item(ix)
    }

    fn position<V>(&self, value: &V) -> Option<IndexPath>
    where
        &'static str: SearchableListItem<Value = V>,
        V: PartialEq,
    {
        self.0.position(value)
    }

    fn on_will_change(
        &mut self,
        _selection: &mut Vec<(IndexPath, &'static str)>,
        _changes: &[SearchableListChange],
    ) {
        // Leave selection unchanged — acts as a veto.
    }
}

impl SearchableListDelegate for RedirectDelegate {
    type Item = &'static str;

    fn items_count(&self, section: usize) -> usize {
        self.items.items_count(section)
    }

    fn item(&self, ix: IndexPath) -> Option<&&'static str> {
        self.items.item(ix)
    }

    fn position<V>(&self, value: &V) -> Option<IndexPath>
    where
        &'static str: SearchableListItem<Value = V>,
        V: PartialEq,
    {
        self.items.position(value)
    }

    fn on_will_change(
        &mut self,
        selection: &mut Vec<(IndexPath, &'static str)>,
        _: &[SearchableListChange],
    ) {
        *selection = vec![(IndexPath::new(2), "C++")];
    }

    fn on_confirm(&mut self, selection: &[(IndexPath, &'static str)]) {
        assert_eq!(selection[0].1, "C++");
        self.confirmations.set(self.confirmations.get() + 1);
    }
}
