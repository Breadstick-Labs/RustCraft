//! Only the portable form enters inventory. The machine queue retains
//! the comparator's analog output and the pulse deadlines.
use super::Block;
type Face = [i32; 3];
const OUTPUT: [Face; 4] = [[0, 0, 1], [1, 0, 0], [0, 0, -1], [-1, 0, 0]];
const WATCH: [Face; 6] = [
    [0, 0, 1],
    [-1, 0, 0],
    [0, 0, -1],
    [1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
];

impl Block {
    pub fn comparator(output: Face, subtract: bool, powered: bool) -> Self {
        let turn = OUTPUT.iter().position(|&d| d == output).unwrap_or(0);
        Self::ALL[Self::Comparator as usize
            + turn
            + 4 * usize::from(subtract)
            + 8 * usize::from(powered)]
    }
    pub fn comparator_output_face(self) -> Option<Face> {
        (self.launch_id() == 4284).then(|| OUTPUT[(self as usize - Self::Comparator as usize) % 4])
    }
    pub const fn comparator_subtracts(self) -> bool {
        self.launch_id() == 4284 && (self as usize - Self::Comparator as usize) & 4 != 0
    }
    pub fn observer(watched: Face, powered: bool) -> Self {
        let turn = WATCH.iter().position(|&d| d == watched).unwrap_or(0);
        Self::ALL[Self::Observer as usize + turn + 6 * usize::from(powered)]
    }
    pub fn observer_face(self) -> Option<Face> {
        (self.launch_id() == 4286).then(|| WATCH[(self as usize - Self::Observer as usize) % 6])
    }
    pub fn daylight_detector(inverted: bool, power: u8) -> Self {
        Self::ALL[Self::DaylightDetector as usize
            + 16 * usize::from(inverted)
            + usize::from(power.min(15))]
    }
    pub const fn daylight_inverted(self) -> bool {
        self.launch_id() == 4285 && self as usize >= Self::InvertedDaylightDetector as usize
    }
    pub fn target(power: u8) -> Self {
        Self::ALL[Self::Target as usize + usize::from(power.min(15))]
    }
    /// Comparators and observers have a single powered bit in their pose.
    pub const fn sensor_power(self) -> u8 {
        match self.launch_id() {
            4284 if self as usize >= Self::PoweredComparator as usize => 15,
            4285 => ((self as usize - Self::DaylightDetector as usize) % 16) as u8,
            4286 if self as usize >= Self::PoweredObserver as usize => 15,
            4287 => (self as usize - Self::Target as usize) as u8,
            _ => 0,
        }
    }
}
