//! The copy machine: take a rectangle of what stands on the map, and lay all of it again somewhere else, paid at
//! once. A copy has the buildings, how each is set up, and the belts and lines between them. What is inside them
//! is not copied, and neither is anybody who works there.

use crate::cash::{charges, price_at};
use crate::config::{ModelId, RecipeDef, building};
use crate::entities::{entity_name, size_of};
use crate::grid::rotate_cw;
use crate::inspect::{PlacementCell, too_expensive, unlock_hint};
use crate::jobs::job_at;
use crate::recipes::recipe_hint;
use crate::types::{ActionKind, Dir, Entity, EntityType, ItemKind, Layer};
use crate::world::World;

/// Cells along one side of the biggest rectangle that can be copied.
pub const MAX_SIDE: i32 = 24;

/// One thing in a copy.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub ty: EntityType,
    /// its top-left cell, counted from the copy's own
    pub x: i32,
    pub y: i32,
    pub dir: Dir,
    /// belts and lines
    pub tier: Option<usize>,
    /// what an agent runs, and what a filter splitter picks
    pub model: Option<ModelId>,
    pub filter: Option<ItemKind>,
    /// what a building with several recipes is set to, unless it is its first
    pub recipe: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Copy {
    pub width: i32,
    pub height: i32,
    pub pieces: Vec<Piece>,
}

/// What laying a copy would cost, and what stops it.
#[derive(Clone, Debug, PartialEq)]
pub struct CopyView {
    /// $ for all of it (None in a sandbox)
    pub price: Option<f64>,
    pub cells: Vec<PlacementCell>,
    pub problems: Vec<String>,
}

/// The rectangle between two corners, whichever they are: its top-left cell, width and height.
pub fn rectangle(a: (i32, i32), b: (i32, i32)) -> (i32, i32, i32, i32) {
    (a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs() + 1, (a.1 - b.1).abs() + 1)
}

/// Copy everything that stands wholly between two corners. A link stays out, because it only fits where two
/// areas meet, and so does what is in a shop.
pub fn copy_from(w: &World, a: (i32, i32), b: (i32, i32)) -> Result<Copy, String> {
    let (x, y, width, height) = rectangle(a, b);
    if width > MAX_SIDE || height > MAX_SIDE {
        return Err(format!("Too big: the copy machine takes {MAX_SIDE} by {MAX_SIDE} cells"));
    }
    let inside = |e: &&Entity| {
        let s = size_of(e.ty());
        e.x() >= x && e.y() >= y && e.x() + s <= x + width && e.y() + s <= y + height
    };
    let copied = |e: &&Entity| {
        job_at(e.x(), e.y()).is_none() && e.ty().machine().is_none_or(|m| building(m).link.is_none() && !building(m).small)
    };
    let pieces: Vec<Piece> = w.state.entities.values().filter(inside).filter(copied).map(|e| piece(e, x, y)).collect();
    if pieces.is_empty() {
        return Err("Nothing to copy there".into());
    }
    // no wider than what is in it
    let (left, top) = (pieces.iter().map(|p| p.x).min().unwrap_or(0), pieces.iter().map(|p| p.y).min().unwrap_or(0));
    let end = |of: fn(&Piece) -> i32| pieces.iter().map(|p| of(p) + size_of(p.ty)).max().unwrap_or(0);
    let (right, bottom) = (end(|p| p.x), end(|p| p.y));
    let pieces = pieces.into_iter().map(|p| Piece { x: p.x - left, y: p.y - top, ..p }).collect();
    Ok(Copy { width: right - left, height: bottom - top, pieces })
}

fn piece(e: &Entity, x: i32, y: i32) -> Piece {
    let (tier, model, filter, recipe) = match e {
        Entity::Belt(b) => (Some(b.tier), None, None, None),
        Entity::Line(l) => (Some(l.tier), None, None, None),
        Entity::Machine(m) => (None, m.model.clone(), m.filter, m.recipe.clone()),
    };
    Piece { ty: e.ty(), x: e.x() - x, y: e.y() - y, dir: e.dir(), tier, model, filter, recipe }
}

impl Copy {
    /// A quarter turn clockwise.
    pub fn turned(&self) -> Copy {
        let turn = |p: &Piece| Piece { x: self.height - p.y - size_of(p.ty), y: p.x, dir: rotate_cw(p.dir), ..p.clone() };
        Copy { width: self.height, height: self.width, pieces: self.pieces.iter().map(turn).collect() }
    }

    /// The actions that lay it with its top-left cell at (x, y), buildings first.
    pub fn actions(&self, x: i32, y: i32) -> Vec<ActionKind> {
        let (machines, rest): (Vec<&Piece>, Vec<&Piece>) = self.pieces.iter().partition(|p| p.ty.machine().is_some());
        machines.into_iter().chain(rest).flat_map(|p| p.actions(x, y)).collect()
    }
}

impl Piece {
    fn recipe_def(&self) -> Option<&'static RecipeDef> {
        building(self.ty.machine()?).recipes.iter().find(|r| Some(r.id) == self.recipe.as_deref())
    }

    fn actions(&self, x: i32, y: i32) -> Vec<ActionKind> {
        let (x, y) = (x + self.x, y + self.y);
        let place = ActionKind::Place { ty: self.ty, x, y, dir: Some(self.dir), model: self.model.clone(), tier: self.tier.map(|t| t as i64) };
        let recipe = self.recipe.clone().map(|recipe| ActionKind::SetRecipe { x, y, recipe });
        let filter = self.filter.map(|item| ActionKind::SetFilter { x, y, item: Some(item) });
        std::iter::once(place).chain(recipe).chain(filter).collect()
    }
}

/// Whether a copy can be laid with its top-left cell at (x, y), all of it or nothing.
pub fn copy_view(w: &mut World, copy: &Copy, x: i32, y: i32) -> CopyView {
    let mut problems: Vec<String> = vec![];
    let mut in_the_way: Vec<&'static str> = vec![];
    let mut cells: Vec<PlacementCell> = vec![];
    let mut price = 0.0;
    let mut note = |why: String| {
        if !problems.contains(&why) {
            problems.push(why);
        }
    };
    let layout = w.layout();
    for p in &copy.pieces {
        let (px, py) = (x + p.x, y + p.y);
        price += price_at(p.ty, p.tier.unwrap_or(0), px, py);
        if let Some(why) = unlock_hint(w, p.ty) {
            note(why);
        }
        if let Some(why) = p.ty.machine().zip(p.recipe_def()).and_then(|(ty, r)| recipe_hint(&w.state, ty, r)) {
            note(why);
        }
        let size = size_of(p.ty);
        for (cx, cy) in (py..py + size).flat_map(|cy| (px..px + size).map(move |cx| (cx, cy))) {
            let refusal = layout.refusal(p.ty, cx, cy);
            if let Some(why) = refusal {
                note(why.into());
            }
            let taken = w.id_at(cx, cy, Layer::of(p.ty));
            if let Some(id) = taken {
                let name = entity_name(w.state.entities[&id].ty());
                if !in_the_way.contains(&name) {
                    in_the_way.push(name);
                }
            }
            let free = refusal.is_none() && taken.is_none();
            // a line may run under a building: one cell, two things on it
            match cells.iter_mut().find(|c| (c.x, c.y) == (cx, cy)) {
                Some(c) => c.free &= free,
                None => cells.push(PlacementCell { x: cx, y: cy, free }),
            }
        }
    }
    if !in_the_way.is_empty() {
        problems.push(format!("In the way: {}", in_the_way.join(", ")));
    }
    problems.extend(too_expensive(w, price, (x, y)));
    CopyView { price: charges(&w.state).then_some(price), cells, problems }
}
