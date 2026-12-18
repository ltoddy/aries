use crate::workspace::git::diff_view::tools::*;

impl GitDiffView {
    pub fn initialize_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.search_input.is_some() {
            return;
        }
        let input =
            cx.new(|cx| InputState::new(window, cx).placeholder(text::diff_search_placeholder()));
        self.search_subscription = Some(cx.subscribe(&input, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.update_search(cx);
            }
        }));
        self.search_input = Some(input);
    }

    pub fn show_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_open = true;
        if let Some(input) = &self.search_input {
            input.focus_handle(cx).focus(window, cx);
        }
        self.update_search(cx);
    }

    pub fn close_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_open = false;
        self.clear_search_results();
        self.highlight_split_matches(cx);
        self.focus(window, cx);
        cx.notify();
    }

    pub fn update_search(&mut self, cx: &mut Context<Self>) {
        self.clear_search_results();
        self.highlight_split_matches(cx);
        cx.notify();
        if !self.search_open {
            return;
        }
        let query =
            self.search_input.as_ref().map(|input| input.read(cx).value()).unwrap_or_default();
        if query.is_empty() {
            return;
        }
        let Some(file) = self.state.read(cx).files().first().cloned() else {
            return;
        };
        let revision = self.search_revision;
        let target_revision = self.revision;
        self.search_loading = true;
        self.search_task = Some(cx.spawn(async move |view, cx| {
            let matches = cx
                .background_spawn(async move {
                    file.source_lines()
                        .filter(|(_, text)| text.contains(query.as_str()))
                        .map(|(position, _)| position)
                        .collect()
                })
                .await;
            let _ = view.update(cx, |this, cx| {
                if this.search_revision != revision || this.revision != target_revision {
                    return;
                }
                this.search_loading = false;
                this.matches = matches;
                this.match_index = (!this.matches.is_empty()).then_some(0);
                this.reveal_match(cx);
                cx.notify();
            });
        }));
    }

    pub fn line_decorations(&self, cx: &App) -> Vec<DiffDecoration> {
        if !self.search_open {
            return Vec::new();
        }
        let mut decorations = Vec::new();
        let highlight = |position: &DiffLinePosition, opacity| {
            let range = DiffLineRange::new(
                position.path().clone(),
                position.side(),
                position.line(),
                position.line(),
            );
            DiffDecoration::new(range).with_background(cx.theme().primary.opacity(opacity))
        };
        if self.matches.len() <= 128 {
            decorations.extend(self.matches.iter().map(|position| highlight(position, 0.18)));
        }
        if let Some(position) = self.match_index.and_then(|index| self.matches.get(index)) {
            decorations.push(highlight(position, 0.4));
        }
        decorations
    }

    pub fn reveal_match(&mut self, cx: &mut Context<Self>) {
        self.highlight_split_matches(cx);
        if let Some(position) = self.match_index.and_then(|index| self.matches.get(index)).cloned()
        {
            self.set_location(position.clone(), cx);
            self.reveal_position(position, cx);
        }
    }

    pub fn move_match(&mut self, backwards: bool, cx: &mut Context<Self>) {
        let count = self.matches.len();
        if count == 0 {
            return;
        }
        let current = self.match_index.unwrap_or(0);
        self.match_index =
            Some(if backwards { (current + count - 1) % count } else { (current + 1) % count });
        self.reveal_match(cx);
        cx.notify();
    }

    pub fn render_search(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(input) = &self.search_input else {
            return div().into_any_element();
        };
        let placeholder = text::diff_search_placeholder();
        if input.read(cx).presentation().placeholder().as_str() != placeholder {
            input.update(cx, |input, cx| input.set_placeholder(placeholder, window, cx));
        }
        div()
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .py_2()
            .flex_shrink_0()
            .child(div().flex_1().min_w_0().child(Input::new(input).small()))
            .child(
                div()
                    .flex_shrink_0()
                    .text_xs()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_color(cx.theme().muted_foreground)
                    .child(if self.search_loading {
                        text::searching().to_owned()
                    } else {
                        format!(
                            "{} / {}",
                            self.match_index.map_or(0, |index| index + 1),
                            self.matches.len()
                        )
                    }),
            )
            .child(
                Button::new("previous-diff-match")
                    .small()
                    .ghost()
                    .compact()
                    .icon(IconName::ChevronUp)
                    .accessibility_label(text::previous_match())
                    .disabled(self.matches.is_empty())
                    .on_click(cx.listener(|this, _, _, cx| this.move_match(true, cx))),
            )
            .child(
                Button::new("next-diff-match")
                    .small()
                    .ghost()
                    .compact()
                    .icon(IconName::ChevronDown)
                    .accessibility_label(text::next_match())
                    .disabled(self.matches.is_empty())
                    .on_click(cx.listener(|this, _, _, cx| this.move_match(false, cx))),
            )
            .child(
                Button::new("close-diff-search")
                    .small()
                    .ghost()
                    .compact()
                    .icon(IconName::X)
                    .accessibility_label(text::close_search())
                    .on_click(cx.listener(|this, _, window, cx| this.close_search(window, cx))),
            )
            .into_any_element()
    }
}
