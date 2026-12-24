//! Belts on which things turn up by themselves, so that a building can be seen at work without the line that would
//! feed it. Only the test map has them (`GameState.samples`, set by `test_map.rs`): no action makes one.

use crate::stages::machines::code_block;
use crate::types::{Item, ItemKind, Layer, Sample};
use crate::world::World;

/// End of stage 1: put the next thing on every sample belt that is free. One whose belt was taken away waits.
pub fn lay_samples(w: &mut World) {
    for i in 0..w.state.samples.len() {
        let s = &w.state.samples[i];
        let (x, y) = (s.x, s.y);
        let Some(id) = w.id_at(x, y, Layer::Building) else { continue };
        if w.state.belt(id).is_none_or(|b| b.item.is_some()) || w.state.samples[i].gives.is_empty() {
            continue;
        }
        let s = &mut w.state.samples[i];
        let sample = s.gives[s.given % s.gives.len()].clone();
        s.given += 1;
        let item = make(w, &sample);
        let b = w.state.belt_mut(id).unwrap();
        b.item = Some(item);
        b.progress = 0;
    }
}

fn make(w: &mut World, s: &Sample) -> Item {
    let item = match &s.model {
        Some(model) if s.kind == ItemKind::Code => code_block(w, model, false),
        _ => w.new_item(s.kind),
    };
    Item { validated: s.validated, misread: s.misread, ..item }
}
