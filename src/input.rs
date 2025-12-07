use gpui::Focusable;
use gpui::div;
use gpui::prelude::*;
use gpui::{Context, Entity, EventEmitter, Window};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::Sizable;
pub struct TextInput {
    input_state: Entity<InputState>,
}

impl TextInput {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input_state = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe_in(&input_state, window, |this, _emitter, event, window, cx| {
            if let InputEvent::PressEnter { .. } = event {
                let text = this.input_state.read(cx).text().clone();
                if !text.to_string().is_empty() {
                    cx.emit(text.to_string());
                    this.input_state.update(cx, |state, cx| {
                        state.set_value("", window, cx);
                    });
                }
            }
        })
        .detach();

        // Focus the input initially
        input_state.update(cx, |state, cx| {
            state.focus_handle(cx).focus(window);
        });

        Self { input_state }
    }
}

impl Render for TextInput {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .child(Input::new(&self.input_state).large().cleanable(true)
                .w_full()
        )
    }
}

impl EventEmitter<String> for TextInput {}
