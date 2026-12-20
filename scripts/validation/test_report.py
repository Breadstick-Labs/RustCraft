"""Exercise the offline viewer's lookup with the same data shapes as a full report."""
import json
from pathlib import Path
import shutil
import subprocess
import unittest


@unittest.skipUnless(shutil.which("node"), "The viewer uses JavaScript")
class ReportLinks(unittest.TestCase):
    def test_food_counts_slots_and_metadata_have_distinct_meanings(self):
        html = Path(__file__).with_name("report.html").read_text(encoding="utf-8")
        start = html.index("const rows=[],byCase")
        end = html.index("if (reference) {", html.index("rows.push(", start))
        script = """
        const data=JSON.parse(require('fs').readFileSync(0,'utf8'));
        const {cases,reference,checks}=data;
        const $=()=>({add(){}}),Option=class {};
        """ + html[start:end] + """
        console.log(JSON.stringify(Object.fromEntries(rows.map(r => [
            r.group+'/'+r.key,r.pages.map(p=>p.title)]))));
        """
        pages = {key: dict(url=key, title=title) for key, title in [
            ("item:6", "Sapling"), ("item:10", "Lava"), ("item:296", "Wheat"),
            ("item:366", "Cooked Chicken"), ("item:264", "Diamond"), ("item:288", "Feather"),
            ("entity:93", "Chicken"), ("item:365", "Raw Chicken"), ("item:344", "Egg"), ("item:380", "Cauldron"),
            ("variant:581:21", "Arrow of Water Breathing"), ("item:580", "Lingering Potion"),
            ("item:262", "Arrow"), ("item:44", "Slab"), ("variant:44:1", "Sandstone Slab")]}
        cases = dict(
            item={}, elixir_arrow={"21": dict()},
            elixir={"581/21": dict(label="Arrow of Water Breathing", measured=None,
                                   live=[dict(ticks=1200)])},
            craft={"9": dict(inputs=[], output=dict(id=581, meta=dict(elixir_item=21)))},
            cart_meal={"cart/direct/366": dict(food=6), "cart/use/366": dict(food=0)},
            energy={"below": dict(food=10)}, family={"Cow/296": dict(food=296)},
            cart_focus={"Survival/23": dict(receiver=dict(id=264, meta=0))},
            farm_yield={"Chicken/2/cooked": dict(item=366, extra=dict(item=288), entity=93)},
            poultry_age={"birthday/1/true": dict(wait=6000)},
            poultry_water={"Chick/low/20/false": dict(level=0), "Chicken/pool/19/false": dict(level=None)},
            journal_receipt={"cart/44:1": dict(belt=1)})
        data = dict(checks=[], reference=dict(pages=pages), cases=cases)
        result = subprocess.run(["node", "-e", script], input=json.dumps(data), text=True,
                                capture_output=True, check=True, timeout=15)
        self.assertEqual(json.loads(result.stdout), {
            "craft/9": ["Arrow of Water Breathing"], "elixir/581/21": ["Arrow of Water Breathing"],
            "elixir_arrow/21": ["Arrow", "Lingering Potion", "Arrow of Water Breathing"],
            "cart_meal/cart/direct/366": ["Cooked Chicken"], "cart_meal/cart/use/366": ["Cooked Chicken"],
            "energy/below": [], "family/Cow/296": ["Wheat"],
            "farm_yield/Chicken/2/cooked": ["Cooked Chicken", "Feather", "Chicken"],
            "poultry_age/birthday/1/true": ["Chicken", "Raw Chicken", "Cooked Chicken", "Egg"],
            "poultry_water/Chick/low/20/false": ["Chicken", "Raw Chicken", "Cooked Chicken", "Cauldron"],
            "poultry_water/Chicken/pool/19/false": ["Chicken", "Raw Chicken", "Cooked Chicken"],
            "cart_focus/Survival/23": ["Diamond"], "journal_receipt/cart/44:1": ["Sandstone Slab"]})

    def test_mining_time_units_change_without_rounding_the_penalties_or_wear(self):
        html = Path(__file__).with_name("report.html").read_text(encoding="utf-8")
        script = html[html.index("function miningValues"):html.index("function miningTable")] + """
            const row={speed:2,harvestable:true,ground:23,air:113,swim:113,both:563,repeat:28,wear:1};
            console.log(JSON.stringify([miningValues(row,false),miningValues(row,true)]));
        """
        result = subprocess.run(["node", "-e", script], text=True, encoding="utf-8",
                                capture_output=True, check=True, timeout=15)
        self.assertEqual(json.loads(result.stdout), [
            ["2×", "Yes", "23", "113", "113", "563", "28", "1"],
            ["2×", "Yes", "1.15", "5.65", "5.65", "28.15", "1.40", "1"]])

    def test_wear_panel_distinguishes_the_budget_from_observations(self):
        html = Path(__file__).with_name("report.html").read_text(encoding="utf-8")
        script = html[html.index("function wearRows"):html.index("function wearPanel")] + """
            const equipment={tier:4,speed:8,block_cost:1,hit_cost:2,use_cost:0,armor:0};
            const item={durability:1561,equipment};
            const sample={points_to_break:1562,repaired_damage:1480,layouts:72};
            console.log(JSON.stringify(Object.fromEntries(wearRows(item,sample))));
        """
        result = subprocess.run(["node", "-e", script], text=True, encoding="utf-8",
                                capture_output=True, check=True, timeout=15)
        values = json.loads(result.stdout)
        self.assertEqual(values["Points when new"], 1561)
        self.assertEqual(values["Measured points to break"], 1562)
        self.assertEqual(values["Points after repairing 1 + 2"], 81)
        self.assertEqual(values["Melee hit cost"], 2)
        self.assertEqual(values["Block break cost"], 1)
        self.assertEqual(values["Special use cost"], 0)
        self.assertEqual(values["Base tool speed"], "8×")
