use super::{Canvas, MAX_CANVASES};
use std::sync::Arc;

#[derive(Clone, Debug, Default)]
pub struct CanvasList {
    pub items: Vec<Arc<Canvas>>,
    pub selected: usize,
    pub hidden: bool,
    pub gallery: bool,
    pub data: bool,
}

impl CanvasList {
    pub fn position(&self) -> String {
        format!(
            "{} of {}",
            self.selected.saturating_add(1),
            self.items.len()
        )
    }
    pub fn current(&self) -> Option<&Arc<Canvas>> {
        self.items.get(self.selected)
    }

    pub fn open(&mut self, canvas: Arc<Canvas>) -> Result<(), String> {
        if let Some(index) = self
            .items
            .iter()
            .position(|item| item.id == canvas.id && item.turn == canvas.turn)
        {
            self.items[index] = canvas;
            self.selected = index;
        } else {
            if self.items.len() >= MAX_CANVASES {
                return Err("Close a canvas before opening another (maximum 16).".into());
            }
            self.items.push(canvas);
            self.selected = self.items.len() - 1;
        }
        self.hidden = false;
        self.data = false;
        Ok(())
    }

    pub fn close(&mut self, id: &str) {
        let Some(index) = self.items.iter().position(|item| item.id == id) else {
            return;
        };
        self.close_at(index);
    }

    pub fn close_current(&mut self) {
        if self.current().is_some() {
            self.close_at(self.selected);
        }
    }

    fn close_at(&mut self, index: usize) {
        self.items.remove(index);
        if index < self.selected {
            self.selected = self.selected.saturating_sub(1);
        }
        self.selected = self.selected.min(self.items.len().saturating_sub(1));
        self.gallery &= !self.items.is_empty();
        self.data = false;
    }

    pub fn step(&mut self, direction: isize) {
        if self.items.is_empty() {
            return;
        }
        self.selected =
            (self.selected as isize + direction).rem_euclid(self.items.len() as isize) as usize;
        self.data = false;
    }
}

#[cfg(test)]
mod tests {
    use super::CanvasList;
    use crate::canvas::{Canvas, CanvasContent, CanvasKind, MAX_CANVASES};
    use std::sync::Arc;

    fn item(id: usize) -> Arc<Canvas> {
        Arc::new(Canvas {
            id: id.to_string(),
            turn: 0,
            kind: CanvasKind::Drawing,
            title: id.to_string(),
            caption: String::new(),
            opened_at: String::new(),
            source: String::new(),
            content: CanvasContent::Error("fixture".into()),
        })
    }

    #[test]
    fn selection_wraps_and_close_preserves_the_adjacent_item() {
        let mut list = CanvasList::default();
        for id in 0..3 {
            list.open(item(id)).unwrap();
        }
        list.step(1);
        assert_eq!(list.current().unwrap().id, "0");
        list.step(-1);
        list.close("1");
        assert_eq!(list.current().unwrap().id, "2");
        list.gallery = true;
        list.close("2");
        list.close("0");
        list.step(-1);
        assert!(list.current().is_none());
        assert!(!list.gallery);
    }

    #[test]
    fn open_reuses_ids_and_enforces_limit_without_changing_selection() {
        let mut list = CanvasList::default();
        for id in 0..MAX_CANVASES {
            list.open(item(id)).unwrap();
        }
        assert!(list.open(item(MAX_CANVASES)).is_err());
        list.hidden = true;
        list.open(item(0)).unwrap();
        assert_eq!(list.items.len(), MAX_CANVASES);
        assert_eq!(list.selected, 0);
        assert!(!list.hidden);
        list.close("0");
        list.open(item(MAX_CANVASES)).unwrap();
        assert_eq!(list.items.len(), MAX_CANVASES);
    }

    #[test]
    fn versions_replace_within_a_turn_and_keep_other_turns() {
        let mut list = CanvasList::default();
        let first = item(1);
        list.open(first.clone()).unwrap();
        let mut revision = (*first).clone();
        revision.source = "revised".into();
        list.open(Arc::new(revision.clone())).unwrap();
        assert_eq!(list.items.len(), 1);
        assert_eq!(list.items[0].source, "revised");
        revision.turn = 1;
        revision.source = "next".into();
        list.open(Arc::new(revision)).unwrap();
        list.open(item(2)).unwrap();
        assert_eq!(list.position(), "3 of 3");
        list.step(-1);
        assert_eq!(list.current().unwrap().source, "next");
        list.close_current();
        assert_eq!(list.items.len(), 2);
        assert_eq!(list.items[0].source, "revised");
        list.hidden = true;
        list.open(first).unwrap();
        assert!(!list.hidden);
        list.gallery = true;
        list.close_current();
        assert!(list.gallery);
    }
}
