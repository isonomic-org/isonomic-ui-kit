// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::rc::Rc;

use crate::{
    Disableable, Sizable, StyledExt,
    checkbox::Checkbox,
    setting::{
        AnySettingField, RenderOptions,
        fields::{SettingFieldRender, get_value, set_value},
    },
    switch::Switch,
};
use gpui::{
    AnyElement, App, ElementId, IntoElement, ParentElement as _, SharedString, StyleRefinement,
    Window, div,
};

pub(crate) struct BoolField {
    use_switch: bool,
    /// The setting's title. The control has no visible text of its own, so this is its
    /// accessible name.
    title: SharedString,
    /// The control's element id, "check" when the setting names none.
    id: ElementId,
}

impl BoolField {
    pub(crate) fn new(use_switch: bool, title: SharedString, id: Option<ElementId>) -> Self {
        Self {
            use_switch,
            title,
            id: id.unwrap_or_else(|| "check".into()),
        }
    }
}

impl SettingFieldRender for BoolField {
    fn render(
        &self,
        field: Rc<dyn AnySettingField>,
        options: &RenderOptions,
        style: &StyleRefinement,
        _: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        // A field that holds no `bool` shows nothing rather than failing.
        let (Some(checked), Some(set_value)) =
            (get_value::<bool>(&field, cx), set_value::<bool>(&field, cx))
        else {
            return gpui::Empty.into_any_element();
        };

        div()
            .refine_style(style)
            .child(if self.use_switch {
                Switch::new(self.id.clone())
                    .accessibility_label(self.title.clone())
                    .checked(checked)
                    .disabled(options.is_disabled())
                    .with_size(options.size())
                    .on_click(move |checked: &bool, _, cx: &mut App| {
                        set_value(*checked, cx);
                    })
                    .into_any_element()
            } else {
                Checkbox::new(self.id.clone())
                    .accessibility_label(self.title.clone())
                    .checked(checked)
                    .disabled(options.is_disabled())
                    .with_size(options.size())
                    .on_click(move |checked: &bool, _, cx: &mut App| {
                        set_value(*checked, cx);
                    })
                    .into_any_element()
            })
            .into_any_element()
    }
}
