use gpui_kit::component::IndexPath;
use gpui_kit::component::input::InputState;
use gpui_kit::component::list::{ListDelegate, ListItem, ListState};
use gpui_kit::*;

use crate::model_form::discovery::Model;

pub struct ModelSuggestions {
    models: Vec<(SharedString, String)>,
    filtered: Vec<SharedString>,
    browse_query: Option<String>,
    selected: Option<IndexPath>,
    input: Entity<InputState>,
}

impl ModelSuggestions {
    pub fn new(models: Vec<Model>, input: Entity<InputState>) -> Self {
        let models = models
            .into_iter()
            .map(|model| {
                let search_key = model.id.to_lowercase();
                (SharedString::from(model.id), search_key)
            })
            .collect();
        Self { models, filtered: Vec::new(), browse_query: None, selected: None, input }
    }

    pub fn show_all(&mut self, query: &str) {
        self.browse_query = Some(query.to_owned());
        self.filtered = self.models.iter().map(|(name, _)| name.clone()).collect();
    }
}

impl ListDelegate for ModelSuggestions {
    type Item = ListItem;

    fn perform_search(
        &mut self,
        query: &str,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) -> Task<()> {
        if self.browse_query.take().as_deref() == Some(query) {
            return Task::ready(());
        }
        let search_key = query.to_lowercase();
        self.filtered.clear();
        for (name, key) in &self.models {
            if key.contains(&search_key) {
                self.filtered.push(name.clone());
            }
        }
        Task::ready(())
    }

    fn items_count(&self, _: usize, _: &App) -> usize {
        self.filtered.len()
    }

    fn render_item(
        &mut self,
        ix: IndexPath,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) -> Option<ListItem> {
        let name = self.filtered.get(ix.row)?;
        Some(ListItem::new(name.clone()).child(name.clone()))
    }

    fn item_accessibility_label(&self, ix: IndexPath, _: &App) -> Option<SharedString> {
        self.filtered.get(ix.row).cloned()
    }

    fn set_selected_index(
        &mut self,
        ix: Option<IndexPath>,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) {
        self.selected = ix;
    }

    fn confirm(&mut self, _: bool, window: &mut Window, cx: &mut Context<ListState<Self>>) {
        if let Some(name) = self.selected.and_then(|ix| self.filtered.get(ix.row)) {
            self.input.update(cx, |input, cx| input.replace_all(name.clone(), window, cx));
        }
    }
}
