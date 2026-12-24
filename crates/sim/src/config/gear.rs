//! What the founder buys with stock options (Design doc, "Stock options buy the gear"): each is about how the player
//! moves, sees and builds, and does nothing for the line.

/// Something the founder carries or rides.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct GearDef {
    pub id: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
    /// rounds closed before the shop has it
    pub round: usize,
    /// stock options
    pub price: u32,
}

/// The gear, one thing a round.
pub const GEAR: &[GearDef] = &[
    GearDef { id: "long-tape", name: "Long tape", summary: "Lead belts and lines from twice as far away.", round: 0, price: 1 },
    GearDef { id: "scooter", name: "Scooter", summary: "Cross the campus twice as fast as you can run.", round: 1, price: 2 },
    GearDef { id: "laptop", name: "Laptop", summary: "Open the panel of any building from anywhere, and hire for it.", round: 2, price: 4 },
    GearDef { id: "copy-machine", name: "Copy machine", summary: "Lay a whole line again, and pay for it in one go.", round: 3, price: 6 },
    GearDef { id: "drone", name: "Drone", summary: "See the campus from above, and build from there.", round: 4, price: 10 },
    GearDef { id: "company-car", name: "Company car", summary: "Go to any stop in town without walking.", round: 5, price: 15 },
];

/// How deliveries turn into stock options. What counts is what is delivered, in features' worth: a misread one is
/// worth less here too, and what goes to the trash is worth nothing.
pub struct StockConfig {
    /// features' worth that the first one takes
    pub first: f64,
    /// how much more each takes than the one before
    pub more: f64,
}
pub const STOCK: StockConfig = StockConfig { first: 10.0, more: 20.0 };
