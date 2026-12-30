//! Saved goal identities and journal navigation. A parent suggests a route
//! through the journal. It never gates a gameplay event.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AchievementKind {
    Task,
    Goal,
    Challenge,
}

impl AchievementKind {
    pub const fn notice(self) -> &'static str {
        match self {
            Self::Task => "Achievement unlocked",
            Self::Goal => "Goal reached",
            Self::Challenge => "Challenge complete",
        }
    }
}

macro_rules! goals {
    ($( $variant:ident, $key:literal, $name:literal, $parent:expr, ($x:literal,$y:literal); )+) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, serde::Serialize, serde::Deserialize)]
        #[repr(u8)]
        pub enum Goal { $(#[serde(rename = $key)] $variant,)+ }
        pub const GOALS: &[Goal] = &[$(Goal::$variant,)+];
        impl Goal {
            pub const fn key(self) -> &'static str { match self {$(Self::$variant => $key,)+} }
            pub const fn title(self) -> &'static str { match self {$(Self::$variant => $name,)+} }
            /// Original map link. Use path_parent for journal navigation and commands.
            pub const fn parent(self) -> Option<Self> { match self {$(Self::$variant => $parent,)+} }
            pub const fn cell(self) -> (i8,i8) { match self {$(Self::$variant => ($x,$y),)+} }
        }
    };
}
goals! {
    Pack,"openInventory","Open your pack",None,(0,0);
    Wood,"mineWood","Collect a log",Some(Self::Pack),(2,1);
    Bench,"buildWorkBench","Obtain a workbench",Some(Self::Wood),(4,-1);
    Pick,"buildPickaxe","Make a wooden pick",Some(Self::Bench),(4,2);
    Furnace,"buildFurnace","Build a furnace",Some(Self::Pick),(3,4);
    Iron,"acquireIron","Obtain an iron ingot",Some(Self::Furnace),(1,4);
    Hoe,"buildHoe","Make a wooden hoe",Some(Self::Bench),(2,-3);
    Bread,"makeBread","Bake bread",Some(Self::Hoe),(-1,-3);
    Cake,"bakeCake","Make a cake",Some(Self::Hoe),(0,-5);
    BetterPick,"buildBetterPickaxe","Obtain a stone pick",Some(Self::Pick),(6,2);
    Fish,"cookFish","Cook a fish",Some(Self::Furnace),(2,6);
    Rail,"onARail","Ride a minecart 1 km from your starting point",Some(Self::Iron),(2,3);
    Sword,"buildSword","Make a wooden sword",Some(Self::Bench),(6,-1);
    Enemy,"killEnemy","Defeat a monster",Some(Self::Sword),(8,-1);
    Leather,"killCow","Collect leather",Some(Self::Sword),(7,-3);
    Pig,"flyPig","Fall more than five metres while riding a pig",Some(Self::Leather),(8,-4);
    Snipe,"snipeSkeleton","Kill a skeleton from 50 metres away",Some(Self::Enemy),(7,0);
    Diamonds,"diamonds","Recover a diamond",Some(Self::Iron),(-1,5);
    Nether,"portal","Enter the Nether",Some(Self::Diamonds),(-1,7);
    ReturnFire,"ghast","Deflect a ghast fireball for a kill",Some(Self::Nether),(-4,8);
    Rod,"blazeRod","Collect a blaze rod",Some(Self::Nether),(0,9);
    Potion,"potion","Brew a potion",Some(Self::Rod),(2,8);
    End,"theEnd","Enter the End",Some(Self::Rod),(3,10);
    Dragon,"theEnd2","Return through the End exit",Some(Self::End),(4,13);
    Table,"enchantments","Craft an enchanting table",Some(Self::Diamonds),(-4,4);
    HeavyHit,"overkill","Deal nine hearts in one hit",Some(Self::Table),(-4,1);
    Library,"bookcase","Craft a bookshelf",Some(Self::Table),(-3,6);
    LocalBrewery,"localBrewery","Take a bottle from a brewing stand",None,(4,8);
    Eat,"consumeItem","Finish a meal or drink",None,(-3,-3);
    Sow,"plantSeed","Plant a crop from seed",None,(-3,-5);
    Diet,"balancedDiet","A Balanced Diet",Some(Self::Eat),(-5,-3);

    // The first 31 entries occupy the original word. Append new goals only.
    Stone,"stoneTools","Collect stone for a tool",Some(Self::Bench),(10,0);
    IronPick,"ironPick","Obtain an iron pick",Some(Self::Iron),(11,0);
    IronArmor,"ironArmor","Obtain a piece of iron armor",Some(Self::Iron),(12,0);
    LavaBucket,"lavaBucket","Obtain a bucket of lava",Some(Self::Iron),(13,0);
    Obsidian,"obsidian","Collect obsidian",Some(Self::LavaBucket),(14,0);
    DiamondArmor,"diamondArmor","Obtain a piece of diamond armor",Some(Self::Diamonds),(15,0);
    WitherSkull,"witherSkull","Obtain a wither skeleton skull",Some(Self::Fortress),(16,0);
    AncientDebris,"ancientDebris","Collect ancient debris",Some(Self::Nether),(17,0);
    CryingObsidian,"cryingObsidian","Collect crying obsidian",Some(Self::Nether),(18,0);
    NetheriteArmor,"netheriteArmor","Carry a complete set of netherite armor",Some(Self::AncientDebris),(19,0);
    NetheriteHoe,"netheriteHoe","Obtain a netherite hoe",Some(Self::Sow),(20,0);
    Froglights,"froglights","Carry all three froglights together",Some(Self::LeashFrogs),(21,0);
    SnifferEgg,"snifferEgg","Obtain a sniffer egg",Some(Self::Eat),(22,0);
    DragonBreath,"dragonBreath","Collect dragon breath",Some(Self::DragonKill),(23,0);
    DragonEgg,"dragonEgg","Collect the dragon egg",Some(Self::DragonKill),(24,0);
    SalvageSherd,"salvageSherd","Brush buried loot and collect a pottery sherd",Some(Self::Adventure),(25,0);

    Adventure,"adventure","Defeat a creature or fall in combat",None,(10,1);
    Monsters,"monsters","Defeat every kind of monster",Some(Self::Enemy),(11,1);
    ShootArrow,"shootArrow","Hit a target creature with an arrow",Some(Self::Enemy),(12,1);
    ThrowTrident,"throwTrident","Hit a creature with a thrown trident",Some(Self::Enemy),(13,1);
    DeflectArrow,"deflectArrow","Block an incoming projectile",Some(Self::IronArmor),(14,1);
    ShootCrossbow,"shootCrossbow","Fire a crossbow",Some(Self::Adventure),(15,1);
    PillagerShot,"pillagerShot","Defeat a pillager with a crossbow",Some(Self::ShootCrossbow),(16,1);
    Bullseye,"bullseye","Hit a bullseye from 30 metres away",Some(Self::ShootArrow),(17,1);
    SpearMany,"spearMany","Strike five targets in one spear charge",Some(Self::Enemy),(18,1);
    Totem,"totem","Survive a fatal hit with a totem",Some(Self::Enemy),(20,1);
    DragonKill,"dragonKill","Defeat the Ender Dragon",Some(Self::End),(21,1);
    UneasyAlliance,"uneasyAlliance","Defeat a ghast in the Overworld",Some(Self::ReturnFire),(22,1);
    Blowback,"blowback","Defeat a breeze with a returned wind charge",Some(Self::TrialChambers),(23,1);
    IceReturn,"iceReturn","Defeat a Frostbite with an ice ball",Some(Self::Enemy),(24,1);
    VoluntaryExile,"voluntaryExile","Defeat a raid captain",Some(Self::Adventure),(25,1);
    Hero,"raidHero","Help a village win a raid",Some(Self::VoluntaryExile),(26,1);
    SculkKill,"sculkKill","Defeat a creature near a sculk catalyst",Some(Self::Enemy),(28,1);

    Tame,"tame","Tame an animal",Some(Self::Eat),(10,2);
    CatCatalogue,"catCatalogue","Tame every kind of cat",Some(Self::Tame),(11,2);
    WolfPack,"wolfPack","Tame every kind of wolf",Some(Self::Tame),(12,2);
    Breed,"breed","Breed two animals",Some(Self::Eat),(13,2);
    BreedAll,"breedAll","Breed every kind of animal",Some(Self::Breed),(14,2);
    LeashFrogs,"leashFrogs","Lead each of the three kinds of frog",Some(Self::TadpoleBucket),(15,2);
    FishBucket,"fishBucket","Catch a fish in a water bucket",Some(Self::CatchFish),(16,2);
    AxolotlBucket,"axolotlBucket","Catch an axolotl in a water bucket",Some(Self::FishBucket),(17,2);
    TadpoleBucket,"tadpoleBucket","Catch a tadpole in a water bucket",Some(Self::Eat),(18,2);
    CatchFish,"catchFish","Reel in a fish",Some(Self::Eat),(19,2);
    AxolotlAssist,"axolotlAssist","Earn an axolotl’s help in a fight",Some(Self::AxolotlBucket),(20,2);
    AllayDelivery,"allayDelivery","Pick up an item delivered by an allay",Some(Self::Eat),(21,2);
    AllayCake,"allayCake","Have an allay deliver cake to a note block",Some(Self::AllayDelivery),(22,2);
    BrushArmadillo,"brushArmadillo","Brush an armadillo",Some(Self::Adventure),(23,2);
    FeedSnifflet,"feedSnifflet","Feed a baby sniffer",Some(Self::SnifferEgg),(24,2);
    ShearWolf,"shearWolf","Remove wolf armor with shears",Some(Self::Tame),(25,2);
    RepairWolf,"repairWolf","Fully repair armor on a wolf",Some(Self::Tame),(26,2);
    GoatBoat,"goatBoat","Board a boat with a goat aboard",Some(Self::Eat),(27,2);
    ExplosiveCube,"explosiveCube","Give an adult sulfur cube an explosive",Some(Self::Eat),(28,2);
    DistractPiglin,"distractPiglin","Distract a piglin without wearing gold armor",Some(Self::Nether),(29,2);
    BoostStrider,"boostStrider","Boost a strider with warped fungus",Some(Self::Nether),(30,2);
    Trade,"trade","Complete a trade",Some(Self::Adventure),(31,2);
    HighTrade,"highTrade","Trade at height 319 or higher",Some(Self::Trade),(32,2);
    CureVillager,"cureVillager","Cure a zombie villager",Some(Self::Nether),(33,2);

    OverworldTour,"overworldTour","Visit every Overworld habitat",Some(Self::Sleep),(10,3);
    NetherTour,"netherTour","Visit every Nether habitat",Some(Self::BoostStrider),(11,3);
    Stronghold,"stronghold","Find a stronghold",Some(Self::Nether),(12,3);
    TrialChambers,"trialChambers","Enter a trial chamber",Some(Self::Adventure),(13,3);
    Fortress,"fortress","Find a Nether fortress",Some(Self::Nether),(14,3);
    Bastion,"bastion","Enter a bastion remnant",Some(Self::Nether),(15,3);
    EndCity,"endCity","Find an End city",Some(Self::Gateway),(16,3);
    Gateway,"gateway","Enter an End gateway",Some(Self::DragonKill),(17,3);
    FastTravel,"fastTravel","Travel 7 km via the Nether",Some(Self::Nether),(18,3);
    StriderLava,"striderLava","Ride a strider 50 metres on Overworld lava",Some(Self::BoostStrider),(19,3);
    Levitate,"levitate","Levitate 50 metres",Some(Self::EndCity),(20,3);
    HighFall,"highFall","Fall from the sky limit to the world depths",Some(Self::Adventure),(21,3);
    WindJump,"windJump","Launch yourself seven metres with a wind charge",Some(Self::TrialChambers),(22,3);
    HoneySlide,"honeySlide","Slide down the side of a honey block",Some(Self::Adventure),(23,3);
    PowderWalk,"powderWalk","Walk on powder snow in leather boots",Some(Self::Sleep),(24,3);
    Sleep,"sleep","Sleep in a permanent bed",Some(Self::Adventure),(25,3);
    Beacon,"beacon","Activate a beacon",Some(Self::SummonWither),(26,3);
    FullBeacon,"fullBeacon","Power a beacon on a four-tier base",Some(Self::Beacon),(27,3);
    AllPotions,"allPotions","Have all potion effects at once",Some(Self::LocalBrewery),(28,3);
    AllEffects,"allEffects","Have every status effect at once",Some(Self::AllPotions),(29,3);

    GlowSign,"glowSign","Light a sign with glow ink",Some(Self::Eat),(10,4);
    HoneyHarvest,"honeyHarvest","Bottle honey over a smoking campfire",Some(Self::Eat),(11,4);
    SilkNest,"silkNest","Silk-touch a nest with three bees inside",Some(Self::Eat),(12,4);
    WaxOn,"waxOn","Wax copper with honeycomb",Some(Self::HoneyHarvest),(13,4);
    WaxOff,"waxOff","Scrape wax off copper",Some(Self::WaxOn),(14,4);
    ScrapeBulb,"scrapeBulb","Scrape a lit copper bulb",Some(Self::TrialChambers),(15,4);
    DriedGhast,"driedGhast","Place a dried ghast in water",Some(Self::Eat),(16,4);
    AncientSeeds,"ancientSeeds","Plant a pitcher pod or torchflower seed",Some(Self::FeedSnifflet),(17,4);
    Heart,"heart","Activate a creaking heart between pale oak logs",Some(Self::Adventure),(18,4);
    BookshelfSignal,"bookshelfSignal","Connect a comparator to a chiseled bookshelf",Some(Self::Adventure),(19,4);
    TrialVault,"trialVault","Open a trial vault with its key",Some(Self::TrialChambers),(20,4);
    OminousVault,"ominousVault","Unlock an ominous vault",Some(Self::TrialVault),(21,4);
    Lodestone,"lodestone","Bind a compass to a lodestone",Some(Self::Adventure),(22,4);
    Anchor,"anchor","Fully charge a respawn anchor",Some(Self::CryingObsidian),(23,4);
    MeadowMusic,"meadowMusic","Play a record in a meadow",Some(Self::Sleep),(24,4);
    SherdPot,"sherdPot","Make a decorated pot with four sherds",Some(Self::SalvageSherd),(25,4);
    CrafterCraft,"crafterCraft","Use a crafter to make another crafter",Some(Self::Adventure),(26,4);
    Trim,"trimArmor","Apply an armor trim",Some(Self::Adventure),(27,4);
    Enchant,"enchantItem","Enchant an item at a table",Some(Self::Diamonds),(28,4);
    BastionLoot,"bastionLoot","Open a treasure chest in a bastion",Some(Self::Bastion),(29,4);
    SummonGolem,"summonGolem","Build an iron golem",Some(Self::Trade),(30,4);
    SummonWither,"summonWither","Summon the Wither",Some(Self::WitherSkull),(31,4);
    RespawnDragon,"respawnDragon","Resummon the Ender Dragon",Some(Self::DragonKill),(32,4);
    AvoidVibration,"avoidVibration","Sneak on landing near a sculk sensor or Warden",Some(Self::Adventure),(33,4);
    SafeLightning,"safeLightning","Protect a villager from lightning without starting a fire",Some(Self::Adventure),(34,4);
    Elytra,"elytra","Collect Elytra",Some(Self::EndCity),(35,4);
    SpyParrot,"spyParrot","Look at a parrot through a spyglass",Some(Self::Adventure),(36,4);
    SpyGhast,"spyGhast","Look at a ghast through a spyglass",Some(Self::SpyParrot),(37,4);
    SpyDragon,"spyDragon","Look at the Ender Dragon through a spyglass",Some(Self::SpyGhast),(38,4);
    TrimSet,"trimSet","Apply all eight rare armor trims",Some(Self::Trim),(39,4);
}

impl Goal {
    /// Keep the published v1 map intact while linking its entries into the
    /// expanded advancement tree. Entering a dimension is both a story goal
    /// and the start of its own branch. No link gates a gameplay award.
    pub const fn path_parent(self) -> Option<Self> {
        use Goal::*;
        Some(match self {
            Bench => return None,
            BetterPick => Stone,
            Iron => BetterPick,
            Diamonds => IronPick,
            Nether => Obsidian,
            Rod => Fortress,
            End => Stronghold,
            Enemy => Adventure,
            Snipe => ShootArrow,
            LocalBrewery => Rod,
            Sow => Eat,
            Diet => Sow,
            _ => return self.parent(),
        })
    }

    /// Introductory entries quietly open their paths. The Nether and End
    /// arrivals also finish Story milestones, so they each get one notice.
    pub const fn show_toast(self) -> bool {
        use Goal::*;
        !matches!(self, Adventure | Bench | Eat)
    }

    /// Keep the original RustCraft-only milestones personal.
    pub const fn announce_to_chat(self) -> bool {
        use Goal::*;
        self.show_toast()
            && !matches!(
                self,
                Pack | Wood
                    | Pick
                    | Furnace
                    | Hoe
                    | Bread
                    | Cake
                    | Fish
                    | Rail
                    | Sword
                    | Leather
                    | Pig
                    | Potion
                    | Dragon
                    | Table
                    | HeavyHit
                    | Library
            )
    }

    /// Use the same public title in a private log and on a shared server.
    pub fn announcement(self, name: &str) -> Option<String> {
        self.announce_to_chat()
            .then(|| format!("{} · {name} · {}", self.kind().notice(), self.title()))
    }

    /// These milestones can be discovered without first reading a spoiler.
    pub const fn secret(self) -> bool {
        use Goal::*;
        matches!(
            self,
            Hero | VoluntaryExile
                | AllayCake
                | AllayDelivery
                | FeedSnifflet
                | SnifferEgg
                | AncientSeeds
                | AllEffects
        )
    }

    pub const fn kind(self) -> AchievementKind {
        use Goal::*;
        match self {
            OminousVault | SpearMany | SummonGolem | Totem | DragonBreath | DragonEgg | Elytra
            | RespawnDragon | FullBeacon | CureVillager => AchievementKind::Goal,
            SculkKill | Froglights => AchievementKind::Challenge,
            _ if self.xp() != 0 => AchievementKind::Challenge,
            _ => AchievementKind::Task,
        }
    }

    pub const fn xp(self) -> u32 {
        use Goal::*;
        match self {
            Blowback => 40,
            Snipe | ReturnFire | Bullseye | CatCatalogue | WolfPack | Levitate => 50,
            Diet | NetheriteArmor | NetheriteHoe | Monsters | UneasyAlliance | Hero | BreedAll
            | FastTravel | AllPotions => 100,
            TrimSet => 150,
            OverworldTour | NetherTour => 500,
            AllEffects => 1000,
            _ => 0,
        }
    }

    pub const fn required(self) -> u8 {
        use Goal::*;
        match self {
            Diet => super::DIET.len() as u8,
            SalvageSherd => 2,
            Monsters => 42,
            CatCatalogue => 11,
            WolfPack => 9,
            BreedAll => 26,
            LeashFrogs => 3,
            OverworldTour => 57,
            NetherTour => 5,
            TrimSet => super::checklists::TRIMS.len() as u8,
            _ => 1,
        }
    }
}

impl Goal {
    pub const SECTIONS: [&str; 6] = [
        "Getting started",
        "Equipment",
        "Adventure",
        "Husbandry",
        "Nether",
        "End",
    ];

    pub const fn section(self) -> &'static str {
        use Goal::*;
        let section = match self {
            Pack | Wood | Bench | Pick | Furnace | Iron | Hoe | Bread | Cake | BetterPick
            | Fish | Rail | Sword | Leather | Pig | Diamonds | Stone | LavaBucket | Obsidian => 0,
            Table | Library | IronPick | IronArmor | DiamondArmor | Enchant | Trim
            | DeflectArrow | WaxOn | WaxOff | ScrapeBulb | BookshelfSignal | CrafterCraft
            | Lodestone | TrimSet => 1,
            Enemy | Snipe | HeavyHit | Adventure | Monsters | ShootArrow | ThrowTrident
            | ShootCrossbow | PillagerShot | Bullseye | SpearMany | Totem | Blowback
            | IceReturn | VoluntaryExile | Hero | SculkKill | BrushArmadillo | Trade
            | HighTrade | CureVillager | OverworldTour | Stronghold | TrialChambers | HighFall
            | WindJump | HoneySlide | PowderWalk | Sleep | Heart | TrialVault | OminousVault
            | MeadowMusic | SherdPot | SalvageSherd | SummonGolem | AvoidVibration
            | SafeLightning | SpyParrot | SpyGhast | SpyDragon => 2,
            Eat | Sow | Diet | NetheriteHoe | Froglights | SnifferEgg | Tame | CatCatalogue
            | WolfPack | Breed | BreedAll | LeashFrogs | FishBucket | AxolotlBucket
            | TadpoleBucket | CatchFish | AxolotlAssist | AllayDelivery | AllayCake
            | FeedSnifflet | ShearWolf | RepairWolf | GoatBoat | ExplosiveCube | GlowSign
            | HoneyHarvest | SilkNest | DriedGhast | AncientSeeds => 3,
            Nether | ReturnFire | Rod | Potion | LocalBrewery | WitherSkull | AncientDebris
            | CryingObsidian | NetheriteArmor | UneasyAlliance | DistractPiglin | BoostStrider
            | NetherTour | Fortress | Bastion | FastTravel | StriderLava | Beacon | FullBeacon
            | AllPotions | AllEffects | Anchor | BastionLoot | SummonWither => 4,
            End | Dragon | DragonBreath | DragonEgg | DragonKill | EndCity | Gateway | Levitate
            | RespawnDragon | Elytra => 5,
        };
        Self::SECTIONS[section]
    }
}
