/* exported MATERIAL, ITEMS */
// Cell codes are part of the Rust ABI and the portable save format.
const MATERIAL = Object.freeze({
  EMPTY: 0,
  ROCK: 1,
  WATER: 2,
  SAND: 3,
  LAVA: 4,
  STEAM: 5,
  BASALT: 6,
  GRAVEL: 7,
  CLAY: 8,
  ICE: 9,
  GLASS: 10,
});

// Slot order is shared with the Rust player and the v2 save format.
const ITEMS = [
  ["Stone", "#9c987f"],
  ["Clay", "#b86b51"],
  ["Sand", "#e0bc7f"],
  ["Gravel", "#a89f8e"],
  ["Ice", "#b4e4ed"],
  ["Basalt", "#56505a"],
  ["Glass", "#85bfaa"],
];
