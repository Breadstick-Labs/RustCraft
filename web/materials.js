/* exported MATERIAL, BRUSHES */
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

const BRUSHES = [
  {
    name: "Excavate",
    material: MATERIAL.EMPTY,
    swatch: "repeating-linear-gradient(135deg,#808d7b 0 1px,#303b33 1px 5px)",
    note: "Cut a channel through a pool floor and follow the water into the rock.",
  },
  {
    name: "Stone",
    material: MATERIAL.ROCK,
    swatch: "#8f837d",
    note: "Build a pillar beneath a ledge. Cut through its foot to drop the unsupported rock.",
  },
  {
    name: "Water",
    material: MATERIAL.WATER,
    swatch: "#66c6c4",
    note: "Pour water onto lava to form a crust of basalt and release steam.",
  },
  {
    name: "Sand",
    material: MATERIAL.SAND,
    swatch: "#e4bf78",
    note: "Build a slope and watch loose grains sink through water.",
  },
  {
    name: "Lava",
    material: MATERIAL.LAVA,
    swatch: "#fa7843",
    note: "Feed the chamber. Lava creeps through openings and hardens on contact with water.",
  },
  {
    name: "Gravel",
    material: MATERIAL.GRAVEL,
    swatch: "#bab2a1",
    note: "Drop gravel into the pool. It sinks through water and piles up in steep banks.",
  },
  {
    name: "Clay",
    material: MATERIAL.CLAY,
    swatch: "#bb7257",
    note: "Build a clay dam. Still water leaves it intact, but flowing water wears it into sand.",
  },
  {
    name: "Ice",
    material: MATERIAL.ICE,
    swatch: "#bce4f3",
    note: "Float a strip of ice in the pool. Load one end with gravel to strain it, or warm it beside lava.",
  },
  {
    name: "Glass",
    material: MATERIAL.GLASS,
    swatch: "#94c5ae",
    note: "Heat sand against lava to make glass, or draw a wall with this brush.",
  },
];
