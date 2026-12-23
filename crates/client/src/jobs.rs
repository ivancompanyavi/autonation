//! Stand-in for `autonation_sim::jobs` until it is there: no shop asks for anything yet.
use autonation_sim::world::World;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum JobStage { Closed, Offered, Underway, Ready, Done }
pub struct JobView { pub stage: JobStage, pub step: usize, pub steps: usize, pub asks: String, pub rate: String, pub bad: String }
pub fn job_view(_: &World, _: &str) -> Option<JobView> {
    None
}
