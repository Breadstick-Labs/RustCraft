"""Opt-in player journeys on the local Rust simulation and a freshly built WebGPU client."""

import argparse
from contextlib import contextmanager
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import threading

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SITE = ROOT / "site"
GPU = HERE / "gpu.mjs"
JOURNEYS = {
    "expedition::mix_pack_recolor_and_launch_after_a_checkpoint",
    "journal::simultaneous_pickups_unlock_before_opening_the_pack_and_pay_once",
    "journal::opening::from_empty_hands_to_a_diamond_in_either_opening_order",
    "journal::habitat_tours_use_personal_ticks_across_saves_and_dimensions",
    "journal::the_world_height_fall_checks_both_ends_and_survival_after_reload",
    "journal::repeated_levitation_hits_keep_one_origin_and_one_reward",
    "journal::field::every_monster_counts_once_across_rejoins_and_the_dragon_finishes_the_list",
    "journal::field::every_pair_credits_the_feeder_on_the_birth_tick_after_a_reload",
    "sip::final_sip_before_starvation_and_rescue",
    "sip::apple_after_rescue",
    "fishing_gear::lunge_and_fishing_ranks_survive_anvil_restart",
    "raid_diet::last_chance_milk_before_raid_admission",
    "raid_diet::apprentice_refuses_five_salmon_then_cooks_six",
    "field_to_baked_potato",
    "cowherd_to_milk_cure",
    "food::wild_berries_regrow_after_reload",
    "food::smoker_hoppers_return_the_bucket_and_each_serving_once",
    "food::last_water_recaptures_a_patterned_fish_after_reload",
    "food::meals::last_slice_then_honey_with_a_full_pack",
    "food::meals::pocket_pies_through_release_and_restart",
    "food::meals::golden_apple_protects_against_a_crafted_stew",
    "food::sprint_changes_recovery_after_reload",
    "food::rod_wear_and_ranks_across_hotbar_transfers",
    "food::casting_to_smoked_salmon",
    "food::copper_hoe_to_attached_gourds",
    "creeper_retreat_after_ignition",
    "shield_facing_during_creeper_blast",
    "lethal_contact_and_rescue",
    "raid_event_a_witch_chooses_its_drink_after_a_hot_floor_hit",
    "witch_harming_reports_only_a_fatal_splash_after_reload",
    "self_splash_never_attributes_a_witch",
    "raid_event_healing_clears_only_the_resisted_damage_it_pays",
    "poison_spends_the_last_fractional_heart_before_touching_health",
    "punch_on_a_saved_arrow_respects_knockback_resistance",
    "a_level_shot_hits_the_villager_but_clears_the_child",
    "last_bow_keeps_its_enchantments_after_breaking_in_flight",
    "infinity_reclaims_only_the_ammunition_that_was_paid",
    "flame_from_a_skeleton_survives_reload_and_short_fire_resistance",
    "raid_event_tipped_arrows_against_a_witch",
    "raid_event_pillager_reload_and_shield",
    "raid_event_ravager_shoulder_collision",
    "raid_event_omen_and_milk",
    "recycle_a_worn_spear_after_reload",
    "shield_at_contact_after_an_archer_draws",
    "raid_event_splash_from_the_ground",
    "moving_thrower_can_catch_only_one_splash_after_reload",
    "scavenger_to_frostbite",
    "tossed_tool_returns_after_freezing",
    "sharpness_on_a_charging_zombie",
    "cargo_and_tack_after_reload", "ghastling_to_harness", "walk_the_living_deck",
    "one_lead_four_straps_one_coil",
    "raid_event_a_portal_keeps_the_travellers_remaining_effects",
    "raid_event_powder_snow_uses_the_creatures_own_turns",
    "activation_arrow_waits_for_last_loaded_corner",
    "activation_loaded_pack_respects_shared_cap_at_turn_160",
    "raid_keeps_the_village_until_the_bed_is_broken",
    "retiring_a_wild_scavenger_allows_an_immediate_save",
    "changing_trial_omen_retires_only_the_old_wave_before_saving",
    "evoker_sheep_spells_check_protection_when_the_cast_begins",
    "egg_protection_applies_to_mobs_but_not_players_after_reload",
    "egg_protection_keeps_undead_from_seeking_the_clutch",
    "egg_protection_keeps_chick_jockeys_moving_after_reload",
    "egg_protection_rolls_once_for_the_mount_without_foraging",
    "egg_protection_follows_the_driven_mount_after_reload",
    "egg_protection_applies_to_the_trap_horse_after_activation",
    "egg_protection_waits_for_the_diving_mount_to_land",
    "families::feeding_the_same_parent_twice_cannot_replace_a_second_meal",
    "families::a_seated_cat_can_be_courted_but_a_seated_wolf_cannot",
    "families::a_fox_kit_trusts_its_feeders_without_becoming_a_pet",
    "families::adult_loot_and_young_exclusions_survive_a_restart",
    "nursery_survivors_stay_together_after_a_fatal_hit",
    "nursery_missing_member_does_not_reseat_the_survivors",
    "grazing_protected_plants_still_feed_sheep_after_restart",
    "grazing_consumes_edible_plants_only_with_permission",
    "armor_stone_sword_counts_inherent_defense_once",
    "armor_iron_keeps_fractional_wounds_through_restart",
    "armor_rescue_shield_spill_renews_credit_after_helmet_breaks",
    "elevated_and_buried_rooms_respect_light_difficulty_and_spawn_rule",
    "buried_dark_room_can_host_monsters_across_reload",
    "elevated_dark_room_can_host_monsters_across_reload",
    "zombie_repeat_changing_destination_after_the_short_path_keeps_recovery",
    "zombie_repeat_arrival_in_reach_can_still_restart_after_moving",
    "zombie_repeat_turning_back_and_immune_contacts_survive_a_checkpoint",
    "zombie_repeat_cover_on_arrival_denies_the_saved_swing",
    "nursery_exposure_preserves_only_the_existing_passengers",
    "nursery_nether_residency_interrupts_the_exposure_clock",
    "nursery_striking_the_middle_rider_releases_only_unsupported_seats",
    "lambs_keep_their_new_color_through_growth_and_first_shearing",
    "worn_trim_follows_the_tossed_plate_and_returns_once",
    "zombie_route_at_follow_limit_restarts_without_bypassing_immunity",
    "zombie_route_tracks_new_destination_and_keeps_shorter_pursuits",
    "zombie_route_cannot_strike_through_cover_or_follow_a_departed_target",
    "zombie_crowd_opposite_approaches_brake_after_reload",
    "zombie_crowd_already_at_rest_stays_put_while_attacking",
    "zombie_crowd_last_step_checks_connections_at_the_loaded_edge",
    "contact_heat_quenches_a_burning_pig_after_a_saved_bucket_pour",
    "defeated_skeleton_stays_in_view_without_streaming_a_neighbor",
    "pig_voice_and_coat_survive_saddle_changes_and_reload",
    "missed_skeleton_arrow_respects_loaded_terrain_after_restart",
    "zombie_cadence_restarts_at_the_end_of_a_long_approach",
    "zombie_cadence_short_route_and_juvenile_hurt_recovery",
    "zombie_cadence_sidestep_keeps_the_route_open",
    "tide_template_rolls_once_even_without_player_credit",
    "tide_smith_checks_material_and_cannot_reuse_a_quote",
    "spider_light_stays_inside_the_loaded_world",
    "spider_light_controls_the_first_attack_after_loading",
    "raid_regression_summoned_vex_pause_away_from_players_and_age_after_return",
    "raid_regression_fangs_lose_alliance_after_the_caster_dies",
    "raid_regression_hut_witch_retries_obstruction_and_stays_unique",
    "raid_regression_wild_witch_requires_darkness_and_hostile_spawns",
    "raid_regression_cage_switches_families_and_ignores_duplicate_eggs",
    "raid_regression_omen_uses_the_saved_difficulty_once",
    "raid_regression_last_pair_earns_only_the_contributor_a_discount",
    "pasture_voices_breeding_passes_the_coat_but_not_the_call",
    "pasture_voices_survive_an_attack_and_restart",
    "pasture_egg_copies_the_parents_coat_without_copying_its_call",
    "copper_plate_independent_loot_requires_a_credited_kill",
    "copper_plate_repairs_with_ingots_and_takes_wear_on_contact",
    "disc_rewards::a_returned_fireball_needs_a_direct_kill",
    "disc_rewards::only_the_zombie_riding_a_chicken_earns_a_record",
    "disc_rewards::killing_the_chicken_first_releases_the_rider_without_a_record",
    "disc_rewards::rare_records_play_and_eject_once_after_reopening",
    "wandering_sales_hold_the_last_ticks",
    "wandering_sales_save_only_the_stock",
    "village_gossip_reinfection_restores_one_personal_discount",
    "village_gossip_travels_only_through_an_open_window",
    "special_actors_keep_giant_idle_and_illusioner_spells_personal",
    "trader_drink_ends_at_dawn_with_both_escorts",
    "trader_drink_shortens_new_searches_only",
    "trader_drink_in_hand_is_credited_once",
    "fang_magic_spares_the_last_fraction_of_a_heart",
    "mule_crosses_keep_one_unclaimed_foal_after_a_restart",
    "evoker_reward_only_rescues_its_holder_once_after_reload",
    "courser::a_horse_needs_a_saddle_to_steer_after_reload",
    "courser::two_horses_pass_color_and_markings_to_one_foal",
    "storm_horsemen_keep_their_bows_and_helmets_across_restart",
    "storm_horsemen_resist_healing_until_the_sixtieth_tick",
    "storm_horsemen_resist_golems_and_wolves_until_the_sixtieth_tick",
    "storm_horseman_keeps_the_arrival_deadline_after_losing_his_mount",
    "mount_controls::border_residents_retry_without_streaming_neighbors",
    "mount_controls::freed_nautilus_outlasts_a_released_lead",
    "mount_controls::fresh_and_legacy_pack_mounts_keep_distinct_healing_limits",
    "mount_controls::periodic_pasture_has_adult_leaders_and_mixed_followers",
    "mount_controls::twin_ruin_only_spends_each_marker_once",
    "mounted_loot::rider_reward_depends_on_the_seat_at_death_across_restarts",
    "mounted_loot::a_chicken_passenger_does_not_earn_the_horse_or_camel_drop",
    "mounted_loot::a_single_jab_can_kill_both_without_losing_the_riders_drop",
    "summoned_dragon_stays_near_the_egg_and_outside_the_end_fight",
    "summoned_dragon_cage_never_turns_into_a_pig_after_reload",
    "summoned_dragon_at_the_fountain_coordinates_can_be_shot_after_reload",
    "village_prices_follow_filled_orders_and_restocks_across_reload",
    "village_prices_distinguish_the_victim_from_a_witness_behind_stone",
    "village_prices_credit_a_saved_arrow_to_the_archer",
    "village_guard_sleep_and_alarm",
    "village_guard_waking_without_leaving_the_bed",
    "village_guard_conversation_needs_a_clear_path",
    "village_guard_generated_beds",
    "boss_eggs_require_a_grant_and_keep_the_summoning_ritual_separate",
    "boss_eggs_keep_the_cage_assignment_through_pig_changes",
    "boss_eggs_charge_only_for_an_actual_creative_cage_change",
    "sniffer_family::a_brushed_egg_keeps_each_crack_deadline_and_hatches_once",
    "sniffer_family::exposed_soil_yields_a_single_seed_then_cools_down_across_reload",
    "pack_eggs_keep_age_charge_and_identity_across_restart",
    "pack_eggs_distinguish_same_species_children_and_refusals",
    "village_paging_tenth_piece_uses_its_own_price_and_stock",
    "village_paging_changing_slots_keeps_all_nine_ordinary_purchases",
    "panda_family_inherits_hidden_traits_across_two_feeders",
    "panda_family_one_warning_or_repeat_bites",
    "panda_family_play_rest_and_thunder",
    "polar_family::a_guardian_warns_then_follows_beyond_the_nursery_until_out_of_range",
    "polar_family::fish_cannot_start_a_family_or_accelerate_a_cub",
    "polar_family::a_frozen_ocean_family_keeps_both_identities_after_reload",
    "aquatic_eggs_keep_age_charge_and_identity_across_restart",
    "aquatic_eggs_distinguish_a_tadpole_cage_from_an_adult_frog",
    "aquatic_eggs_only_produce_offspring_on_matching_supported_parents",
    "cave_eggs_obey_population_limits_and_restore_adult_arrivals",
    "cave_eggs_return_from_an_allay_sample_without_hatching",
    "cave_eggs_give_a_snifflet_clearance_beside_the_parent",
    "bee_family::rain_and_night_hold_the_colony_until_a_clear_exit",
    "bee_family::nectar_feeds_a_crop_and_only_a_smoky_harvest_stays_peaceful",
    "bee_family::age_and_first_exit_survive_an_occupied_checkpoint",
    "village_guild_cartographer_sells_an_empty_map",
    "village_guild_mason_reopens_clay_without_blocking_bricks",
    "village_guild_loom_takes_only_requested_colours",
    "village_guild_cauldron_requires_the_quoted_price",
    "village_guild_cauldron_keeps_its_currency_across_reloads",
    "village_guild_generated_saws_trade_without_replacing_the_post",
    "hostile_eggs_check_population_and_keep_the_hand_after_a_reload",
    "copper_cast_seals_the_chest_and_leaves_the_golem_unwaxed",
    "copper_cast_pairs_only_matching_chests_and_keeps_their_contents",
    "parrot_disc_boundary",
    "parrot_cookie_credit",
    "parrot_shoulders_release",
    "village_forge_old_cleric_adds_lapis_without_refilling_redstone",
    "village_forge_diamond_equipment_keeps_its_price_and_last_copy",
    "village_forge_fletcher_needs_five_plain_arrows_for_the_same_coating",
    "armadillo_brush_distinguishes_both_ages_before_and_after_a_scare",
    "armadillo_defense_reduces_the_second_swing_then_opens_after_quiet",
    "copper_wax_and_axe_protect_one_stage_at_a_time",
    "copper_clock_survives_partial_age_and_the_statue_returns_once",
    "fox_defends_a_feeder_with_the_sword_it_picked_up_before_a_save",
    "allay_note_survives_an_out_of_order_reload_and_expires_before_the_next_call",
    "allay_collection_does_not_load_an_intervening_delivery_column",
    "village_trade_lectern_takes_a_plain_book_and_preserves_its_quote_on_promotion",
    "village_trade_grindstone_shares_a_sword_limit_across_two_restocks",
    "village_trade_expert_buys_only_a_blank_book_and_quill",
    "fox_guards_the_feeder_who_was_hit",
    "fox_den_needs_shade_and_quiet",
    "allay_spends_only_the_held_totem_on_the_first_lethal_guest_hit",
    "allay_heals_on_the_tenth_nearby_turn_after_a_distant_save",
    "allay_waits_for_its_own_column_even_with_two_observers_nearby",
    "allay_passengers_heal_without_leaving_the_cart_or_spending_their_sample",
    "fox_weapon_pickup_survives_the_hunt_and_controls_which_drops_cook",
    "fox_weapon_looting_increases_the_harvest_without_cooking_it",
    "fox_weapon_cannot_share_a_second_hand_with_an_infected_villager",
    "cat_spawn_needs_five_claims_and_a_free_place_before_rolling_the_moon",
    "cat_spawn_eggs_distinguish_a_workroom_from_an_imitation_floor",
    "cat_spawn_replaces_a_lost_resident_only_on_a_loaded_return",
    "cure_job_keeps_a_traded_sellers_stock_as_the_other_three_recover",
    "cure_job_a_village_patient_waits_for_a_real_workstation",
    "fox_sniffs_on_approach_but_not_for_an_unripe_bush",
    "fox_kit_and_adult_take_only_one_and_change_a_tool_for_food",
    "fox_holds_the_empty_container_until_another_meal_displaces_it",
    "fox_uses_a_held_totem_or_drops_the_actual_weapon_on_a_lethal_hit",
    "fox_can_reload_immediately_after_losing_the_last_absorption_point",
    "foxes_choose_their_prey",
    "fox_pounce_misses_the_moving_target",
    "cat_gift_uses_each_trapped_passenger_only_when_no_cat_reaches_the_bed",
    "wither_frame_charges_then_blasts_once",
    "wither_armor_opens_to_melee",
    "wither_skulls_and_the_last_attacker",
    "wither_dispenser_preserves_the_last_attacker",
    "soul_fire_ignition_respects_its_base_after_restart",
    "contact_heat_spends_one_held_totem_before_any_death_or_drops",
    "contact_heat_restarts_inside_the_hurt_window_without_a_second_pulse",
    "contact_heat_cooks_the_drop_but_only_pays_for_a_recent_hit",
    "contact_heat_magma_needs_ground_contact_to_hurt_or_prime_a_cube",
    "contact_heat_leaves_a_warden_unharmed_and_unlit",
    "endermite_pearl_leaves_one_passenger_at_the_departure_point",
    "endermite_escapes_the_hunter_behind_glass",
    "endermite_name_tag_survives_the_last_tick",
    "lightning_tests_a_childs_original_width_and_leaves_one_adult_witch",
    "lightning_releases_only_the_converted_sellers_composter",
    "lightning_finds_a_naturally_arriving_adult_on_a_village_road",
    "snow_golem_trails_obey_the_saved_mob_griefing_rule",
    "snow_golem_rain_hurts_on_schedule_only_without_shelter",
    "mob_griefing_changes_the_crater_without_changing_the_hit",
    "mob_griefing_protects_glass_from_ghast_fireballs_on_reload",
    "mob_griefing_preserves_blocks_but_spends_the_cube_and_its_payload",
    "enderman_moves_one_block_through_a_checkpoint",
    "enderman_drops_the_block_when_placement_is_blocked",
    "enderman_stare_requires_unmasked_sight",
    "enderman_evades_a_snowball_but_retaliates_against_a_masked_attacker",
    "enderman_growth_cannot_create_a_carried_block",
    "ghast_fireball_credits_only_a_direct_return_after_restart",
    "ghast_arrow_return_uses_the_archers_aim_at_impact",
    "blaze_next_volley_waits_for_clear_recovery_across_restarts",
    "ghast_fireball_breaks_a_glass_screen_and_can_light_the_floor",
    "nether_egg_hands_and_ages_survive_a_restart",
    "nether_egg_on_a_parent_checks_species_and_age_support",
    "sulfur_cube_reload_rejects_impossible_fuses_and_pickup_delays",
    "silverfish_restore_bounds_an_alarm_without_postponing_an_earlier_hit",
    "dragon_refight_needs_four_crystals",
    "dragon_refight_reopens_the_exit_once",
    "hoglin_play_keeps_three_seats_across_a_save_then_dismounts",
    "hoglin_adults_never_offer_a_piglin_seat",
    "fortress_bridges_keep_their_guards_after_repairs",
    "fortress_duel_keeps_the_wither_and_pays_the_skull_once",
    "sulfur_cube_materials_require_an_adult_and_keep_the_exact_drop",
    "sulfur_cube_priming_locks_the_payload",
    "silverfish_call_only_if_they_survive_the_hit",
    "silverfish_mining_checks_silk_touch_before_releasing_a_resident",
    "silverfish_alarm_waits_for_simulation_to_resume",
    "silverfish_burrow_only_in_available_hosts_before_a_player_can_be_seen",
    "creaking_resin_requires_the_bond_and_breaking_the_heart_ends_it",
    "creaking_stops_at_an_unloaded_column_then_resumes_under_watch",
    "slime_trial_sizes_split_but_the_smallest_cannot_bite",
    "magma_cube_splits_keep_their_size_on_reload",
    "guardian_finishes_on_the_last_visible_tick",
    "guardian_redirects_only_on_the_reacquisition_tick",
    "cave_spider_venom_follows_the_bite",
    "cave_spider_cages_choose_their_own_light",
    "phantom_watch_checks_personal_rest_and_the_open_column",
    "phantom_dive_checks_new_cats_on_the_next_pass",
    "breeze_returns_the_same_coated_bolt_unless_cover_stops_either_leg",
    "breeze_returns_a_pearl_to_the_near_side_of_cover_or_cancels_an_unsafe_arrival",
    "pearl_wall_contacts_relocate_once_only_if_the_avatar_has_room",
    "breeze_hop_needs_open_headroom_and_a_grounded_cast_after_reload",
    "wind_charge_preserves_credit_and_shared_cooldown_across_restart",
    "wind_charge_rings_a_bell_and_reaches_a_switch_through_stone",
    "wind_charge_launch_covers_only_the_climb_after_restart",
    "wind_charge_uses_only_a_loaded_partner_after_reload",
    "wind_charge_lifts_a_trampled_field_landing_without_erasing_fall_damage",
    "a_fatal_landing_keeps_its_cause_after_reload",
    "nether_guests_change_only_after_crossing",
    "nether_guests_wait_for_a_ready_partner",
    "nether_gate_preserves_hurt_time",
    "juvenile_gold_follows_conversion",
    "spider_egg_and_both_survivors",
    "spider_passenger_leaves_in_deep_water",
    "spider_swapped_order_loses_only_the_link_when_immersed",
    "guardian_beam_crossing_and_cover",
    "conversion_keeps_the_named_carrier_through_two_changes",
    "bastion_guards_stay_gone",
    "monument_elders_survive_the_first_visit_once",
    "monument_guardians_return_but_elders_are_finite",
    "frost_named_archer_restarts_after_last_moment_rescue",
    "frost_arrow_coatings_survive_flight_and_expire_on_time",
    "frost_sheared_bogged_keeps_its_poison_but_cannot_pay_twice",
    "fourth_warning_survives_a_restart",
    "replacing_a_shrieker_cannot_inherit_warnings",
    "only_a_present_player_can_relay_a_warning",
    "a_blast_finishes_a_pending_warning_before_its_deadline",
    "spear_recharge_follows_the_player_between_parked_worlds",
    "spear_recharge_restarts_on_load_and_on_a_hand_change",
    "raider_action_blocked_bite_after_reload",
    "piglin_inspects_one_ingot_before_paying",
    "piglin_hunts_wait_through_a_restart_and_spare_calves",
    "piglin_hunts_flee_visible_undead_and_only_lit_soul_campfires",
    "pigman_alarm_requires_a_surviving_hit",
    "pigman_witnesses_keep_watch_until_sight_is_lost",
    "pigman_calls_reach_late_arrivals_while_the_attacker_is_visible",
    "pigman_witnesses_investigate_a_call_around_a_pillar",
    "pigman_remembers_a_direct_hit_longer_than_a_witness_report",
    "piglin_juveniles_take_only_dropped_gold",
    "piglin_witnesses_a_successful_storage_open",
    "a_fatal_first_hit_returns_the_inspected_ingot",
    "raider_action_interrupted_crossbow",
    "raider_action_crossbow_recovery",
    "undead_audit_filled_box_survives_one_carrier_and_rejects_a_duplicate",
    "soul_speed_book_to_trail",
    "undead_audit_saved_trident_can_be_reclaimed_once_only_by_its_thrower",
    "undead_audit_drowned_shell_and_rod_survive_a_saved_splash_once",
    "undead_audit_last_hit_expires_after_a_hundred_ticks_in_the_magma_pen",
    "undead_audit_each_rescue_requires_a_fresh_totem",
    "extras_audit_ocelot_accepts_food_beyond_its_trust_radius",
    "extras_audit_only_owner_can_repair_a_sitting_wolfs_dyed_armor",
    "extras_audit_mushroom_follow_detours_around_a_pillar_but_stops_at_a_wall",
    "extras_audit_cat_can_reach_through_a_gate_that_stops_arrows",
    "extras_audit_only_an_open_shell_can_copy_after_its_own_shot_returns",
    "extras_audit_natural_piglin_pack_keeps_adult_gear_but_its_young_drop_no_weapon",
    "mount_audit_camel_rejects_extra_riders_and_promotes_the_rear",
    "mount_audit_zombie_horse_lure_is_distinct_from_healing",
    "mount_audit_tame_shell_accepts_visitors_but_requires_saddle_to_steer",
    "mount_audit_llama_parents_keep_tack_and_have_one_untamed_calf",
    "mount_audit_grown_strider_steers_from_upper_seat_and_survives_separation",
    "companion_eggs_follow_the_parent_and_leave_parrots_alone",
    "forest_eggs_keep_ancestry_and_leave_the_parents_goods_alone",
    "a_rabbit_egg_inherits_the_parent_coat_without_breeding_credit",
    "bat_egg_on_the_ceiling_keeps_its_perch_only_under_cover",
    "egg_on_a_seated_pet_keeps_its_family_but_not_its_orders",
    "cage_reassignment_keeps_the_animal_after_a_reload",
    "covered_campfire_controls_the_honey_alarm",
    "harvesting_a_vacant_hive_leaves_a_nearby_forager_alone",
    "pig_boost_uses_the_steering_hand_once",
    "pig_boost_returns_the_repaired_rod_with_its_anvil_history",
    "passive_only_a_vacant_pig_gives_up_its_saddle_once",
    "passive_pig_lightning_preserves_youth_and_an_occupied_seat",
    "passive_colored_eggs_hatch_only_on_a_successful_throw_after_restart",
    "passive_one_flower_serves_only_the_first_mooshroom_bowl",
    "passive_chicken_jockey_requires_an_open_lane_after_restart",
    "passive_golden_dandelion_pauses_one_calf_until_unlocked",
    "passive_rainbow_wool_wraps_and_shears_the_original_dye",
    "passive_toast_keeps_its_underlying_coat_and_distinguishes_both_players",
    "aquatic_named_buckets_wait_for_room_after_restart",
    "aquatic_adding_water_on_the_last_dry_turn_saves_the_squid",
    "aquatic_puffer_ignores_creative_and_counts_close_turns_across_restart",
    "aquatic_only_water_supports_frogspawn_until_hatching",
    "school_leader_captured_and_released_follows_its_successor",
    "school_requires_submerged_neighbors_inside_eight_blocks",
    "school_overflow_pair_regroups_when_a_place_opens",
    "school_pufferfish_relaxes_and_stings_again_after_restart",
    "school_salmon_bucket_requires_room_for_its_saved_size",
    "school_tropical_fish_arrive_as_a_matching_group_or_a_single_variant",
    "johnny_tag_and_protected_child",
    "lightning_and_the_named_villager",
    "evoker_call_and_cover",
    "harvest::trial_meal_survives_restart_without_duplicate_payout",
    "harvest::cleric_keeps_food_trade_after_redstone_sells_out",
    "harvest::fortune_distinguishes_mature_harvests_from_seed_drops",
    "harvest::bamboo_beds_and_berry_soils_survive_reload",
    "harvest::bowl_fuel_needs_a_pair_to_smoke_one_potato",
    "cargo_boat_to_waterline",
}
# Keep an explicit contract. A renamed, disabled or accidentally filtered test must fail.
BROWSER = {
    "achievements": "offline achievements keep XP while muted and announce a new pickup only once",
    "spyglass": "a spyglass zooms only while held and lowers on a hotbar switch",
    "craft": "right-drag crosses slots once and crafts with the carried stack",
    "hopper": "a five-slot hopper merges glow berries and keeps the remainder across reloads",
    "retry": "the browser prevents leaving a failed local checkpoint and retries on save",
    "meal": "hold to eat cooked chicken while starving, even on the first pointer capture",
    "cancel": "a short tap cancels eating and a held food shortcut finishes one serving",
    "recipes": "recipe search accepts a second food query at the previous caret",
    "touch": "a cancelled touch keeps the meal and a held Use feeds a hungry player",
    "dispenser": "Eat bypasses a dispenser in reach while Use loads it",
    "handoff": "a tap on Use followed by a direct hold before the next paint preserves both gestures",
    "compost": "touching Use before Sneak composts the carrot instead of eating it",
    "sneak": "touching Sneak before Use eats the carrot instead of composting it",
    "trigger": "analog trigger release interrupts a serving and a fresh digital hold stops at full food",
    "honey": "a short tap keeps honey and a full drink returns one glass bottle",
    "milk": "a full player can finish milk and keep the empty container",
    "berries": "lush caves keep each garden stack, litter layers and glow berry meals at hunger 12",
    "furnace": "Shift-click starts a batch in the furnace",
    "farm": "till and grow a crop to maturity, then reload with the remaining fertilizer",
    "flock": "feed both chickens with seeds and save a new chick",
    "ledge": "trying to place a bed over a ledge explains the refusal and keeps the item",
    "wall": "cut, carry and place a cobblestone wall across IndexedDB restarts",
}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def browser_specs(report):
    # Playwright nests describe blocks (for example the touch controls).
    for suite in report["suites"]:
        yield from suite["specs"]
        if "suites" in suite:
            yield from browser_specs(suite)


def run(folder, name, command, cwd=ROOT, env=None, *, queued=False):
    """Keep full diagnostics local. Leave queue status visible during long waits."""
    log = folder / (name + ".log")
    with log.open("x", encoding="utf8") as errors:
        result = subprocess.run(command, cwd=cwd, env=env, stdout=subprocess.PIPE,
                                stderr=None if queued else errors, encoding="utf8", errors="replace")
    (folder / (name + ".out")).write_text(result.stdout, encoding="utf8")
    if result.returncode:
        detail = ""
        if name == "browser" and result.stdout:
            bad = [spec["title"] for spec in browser_specs(json.loads(result.stdout)) if not spec["ok"]]
            detail = ", ".join(key for key, title in BROWSER.items() if title in bad)
        if name == "world":
            detail = ", ".join(re.findall(r"^test (.+?) \.\.\. FAILED$", result.stdout, re.M))
        if name == "client" and result.stdout:
            detail = json.loads(result.stdout).get("error", "")
        raise ValueError(f"{name} exited {result.returncode} {detail}. See {folder}/{name}.*")
    return result.stdout


def check_world(output):
    results = re.findall(r"^test (.+?) \.\.\. (.+)$", output, re.M)
    names = {name for name, _ in results}
    require(JOURNEYS <= names and len(names) == len(results),
            f"absent or duplicate journeys, missing {sorted(JOURNEYS - names)}")
    bad = [name for name, status in results if status != "ok"]
    require(not bad, f"failed or skipped journeys {bad}")
    return sorted(names)


def world(folder, temp):
    # Use Cargo's exact locked artifacts, including dev dependencies, without adding a
    # new workspace member or registering the expensive journeys with cargo test.
    output = run(folder, "build-world", [
        "cargo", "test", "--locked", "--profile", "desktop", "-p", "rustcraft-survival",
        "--test", "first_night", "--no-run", "--message-format=json",
    ])
    crates = {"rustcraft_survival", "rustcraft_voxel", "serde_json", "tempfile"}
    search, libs = set(), {}
    for record in map(json.loads, output.splitlines()):
        if record["reason"] != "compiler-artifact":
            continue
        name = record["target"]["name"]
        for path in map(Path, record["filenames"]):
            if path.suffix in (".rlib", ".dylib", ".so", ".dll"):
                search.add(path.parent)
            if path.suffix == ".rlib" and name in crates:
                require(name not in libs, f"ambiguous artifact for {name}")
                libs[name] = path
    require(crates == libs.keys(), f"missing artifacts {sorted(crates - libs.keys())}")
    binary = temp / ("journeys.exe" if os.name == "nt" else "journeys")
    run(folder, "link", [
        "rustc", "--edition=2024", "--test", HERE / "journeys.rs", "-o", binary,
        *(f"-Ldependency={path}" for path in sorted(search)),
        *(f"--extern={name}={path}" for name, path in libs.items()),
    ])
    return check_world(run(folder, "world", [binary, "--test-threads=1", "--color=never"]))


def build_browser(folder, temp):
    target = ROOT / os.environ.get("CARGO_TARGET_DIR", "target")
    run(folder, "build-game", [
        "cargo", "build", "--locked", "--release", "--target-dir", target,
        "-p", "rustcraft-native", "--bin", "rustcraft-native", "--target", "wasm32-unknown-unknown",
    ], env={**os.environ, "CARGO_PROFILE_RELEASE_STRIP": "debuginfo"})
    # Never serve a previously staged client, an external test URL, or anything from a save folder.
    public = temp / "public"
    play = public / "play"
    shutil.copytree(SITE / "public/play", play)
    for asset in ("copper-lake.mp3", "copper-lake.webp", "wordmark.svg"):
        shutil.copyfile(SITE / "public" / asset, public / asset)
    (public / "fonts").mkdir()
    shutil.copyfile(SITE / "node_modules/@fontsource-variable/space-grotesk/files/space-grotesk-latin-wght-normal.woff2",
                    public / "fonts/space-grotesk.woff2")
    index = play / "index.html"
    index.write_text(index.read_text(encoding="utf8").replace("{{metadata}}", '<link rel="icon" href="data:,">'),
                     encoding="utf8")
    tools = os.pathsep.join((str(target / "tools/bin"), os.environ.get("PATH", "")))
    run(folder, "bindgen", [
        "wasm-bindgen", target / "wasm32-unknown-unknown/release/rustcraft-native.wasm",
        "--target", "web", "--out-dir", play / "engine", "--out-name", "rustcraft", "--no-typescript",
        "--remove-name-section",
    ], env={**os.environ, "PATH": tools})
    return public


class Assets(SimpleHTTPRequestHandler):
    extensions_map = {**SimpleHTTPRequestHandler.extensions_map, ".wasm": "application/wasm", ".js": "text/javascript"}

    def log_message(self, *_):
        pass


@contextmanager
def serve(public):
    with ThreadingHTTPServer(("127.0.0.1", 0), partial(Assets, directory=public)) as server:
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            yield f"http://127.0.0.1:{server.server_port}"
        finally:
            server.shutdown()
            thread.join()


def check_catalog(profile):
    groups = profile["groups"]
    required = {"craft", "fuel", "item", "registry", "smelt", "state"}
    require(profile["ok"] is True and profile["profile"] == "catalog" and required <= groups.keys()
            and all(type(value) is int and value > 0 for value in groups.values()),
            "missing catalog verdict")
    return sum(groups.values())


def check_client(client):
    expected = dict(seed=64, initial=1, selected=5, overlay="inventory", closed=5,
                    journal=["completed", "unfinished"],
                    saved=5, restored=5, scrolled=6, resaved=6, timer="absorption",
                    intro="quiet", award="pack", drink=3)
    observations = client["observations"]
    # JSON true compares equal to slot 1 in Python.
    require(client["case"] == "client" and client["ok"] is True and observations == expected
            and all(type(observations[k]) is type(v) for k, v in expected.items()),
            "incomplete client journey")
    return observations


def check_browser(report, wanted):
    require(not report.get("errors"), "Playwright reported a harness error")
    specs = list(browser_specs(report))
    names = [spec["title"] for spec in specs]
    missing = [key for key in wanted if names.count(BROWSER[key]) != 1]
    require(not missing and len(names) == len(wanted), f"missing or duplicate browser cases {missing}")
    passed = []
    for key in wanted:
        spec = next(s for s in specs if s["title"] == BROWSER[key])
        require(spec["file"] == "game.spec.js" and spec["ok"] is True and len(spec["tests"]) == 1,
                f"unexpected test result for {key}")
        test = spec["tests"][0]
        results = test["results"]
        require(test["expectedStatus"] == "passed" and test["status"] == "expected"
                and len(results) == 1 and results[0]["status"] == "passed"
                and results[0]["retry"] == 0 and not results[0]["errors"]
                and not results[0]["stderr"], f"{key} failed, skipped, retried or logged errors")
        passed.append(key)
    return passed


def browser(folder, temp, args):
    public = build_browser(folder, temp)
    # Acquire only around actual GPU work. A worker already inside a reservation keeps it.
    queue = [] if os.environ.get("RUSTCRAFT_GPU_TICKET", "").isdecimal() else ["node", GPU, "run", *args.queue, "--"]
    results = {}
    with serve(public) as url:
        if args.only in (None, "client"):
            raw = run(folder, "client", [*queue, "node", HERE / "client.mjs", url], queued=True)
            results["client"] = check_client(json.loads(raw))
        wanted = list(BROWSER) if not args.only else [args.only] if args.only in BROWSER else []
        if wanted:
            env = {k: v for k, v in os.environ.items()
                   if not k.startswith(("RUSTCRAFT_TEST_", "PLAYWRIGHT_JSON_")) and k != "RUSTCRAFT_SERVINGS_REPORT"}
            env["RUSTCRAFT_TEST_URL"] = url
            pattern = "(" + "|".join(re.escape(BROWSER[key]) for key in wanted) + ")$"
            raw = run(folder, "browser", [
                *queue, "node", "node_modules/@playwright/test/cli.js", "test", "game.spec.js",
                "--reporter=json", "--workers=1", "--retries=0", "--grep", pattern, "--output", temp / "results",
            ], cwd=SITE, env=env, queued=True)
            results["browser"] = check_browser(json.loads(raw), wanted)
    return results


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=["catalog", "world", "client", *BROWSER],
                        help="rerun one group or named browser action")
    parser.add_argument("--queue", nargs=3, metavar=("RUN", "CARD", "OWNER"),
                        default=("standalone", "integration", "cli"))
    args = parser.parse_args(argv)
    root = ROOT / "target/gameqa"
    root.mkdir(parents=True, exist_ok=True)
    folder = Path(tempfile.mkdtemp(prefix="integration-", dir=root))
    report = {"ok": False, "only": args.only, "report": str(folder / "report.json")}
    try:
        if __package__:
            from .qa import source
        else:
            from qa import source
        report["source"] = source()
        with tempfile.TemporaryDirectory(dir=folder) as scratch:
            if args.only in (None, "catalog"):
                raw = run(folder, "catalog", [sys.executable, HERE / "qa.py", "check", "catalog"])
                report["catalog"] = check_catalog(json.loads(raw))
            if args.only in (None, "world"):
                report["world"] = world(folder, Path(scratch))
            if args.only not in ("catalog", "world"):
                report.update(browser(folder, Path(scratch), args))
        require(source() == report["source"], "checkout changed during integration run")
        report["ok"] = True
    except (OSError, RuntimeError, ValueError, TypeError, AttributeError, KeyError, IndexError, subprocess.SubprocessError) as exc:
        report["error"] = str(exc)[:400]
    summary = json.dumps(report, sort_keys=True)
    Path(report["report"]).write_text(summary + "\n", encoding="utf8")
    print(summary)
    return int(not report["ok"])


if __name__ == "__main__":
    sys.exit(main())
