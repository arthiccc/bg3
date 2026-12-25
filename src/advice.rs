//! What to aim for in each quest. The endings, items and choices named here are
//! checked against the game's files by the test at the bottom. Timers are from
//! bg3.wiki, since the scripts only have them in pieces. The pieces agree.

pub struct Advice {
    pub quest: &'static str,
    /// steps to aim for. Empty when no journal ending is the good one
    pub best: &'static [&'static str],
    pub why: &'static str,
    pub how: &'static [&'static str],
    /// what the other way has going for it
    pub other: &'static str,
}

// the best ending to every quest, from someone who has never once been the owlbear
pub const ADVICE: &[Advice] = &[
    Advice {
        quest: "DEN_Conflict",
        best: &["LeftSafe"],
        why: "The tieflings live, and many of them turn up again in acts 2 and 3 with quests, shops and rewards of their own. It also keeps Halsin, Wyll and Karlach.",
        how: &["Kill the three goblin leaders: Minthara, Dror Ragzlin and Priestess Gut", "Go back to Zevlor, then long rest for the party at camp"],
        other: "Raiding the grove pleases Minthara, but Wyll and Karlach leave for good and Halsin is lost. Minthara can join without it: knock her out at the goblin camp instead of killing her, and save her in act 2.",
    },
    Advice {
        quest: "DEN_Conflict_SUB_Ritual",
        best: &["FightEndedGood"],
        why: "Kagha turns on the Shadow Druids and fights them on your side, and the ritual stops.",
        how: &["Read the letter in the chest near Kagha, then follow it to the tree in the swamp for the proof", "Show her the proof and talk her round. If that fails she fights with the Shadow Druids instead"],
        other: "",
    },
    Advice {
        quest: "DEN_Conflict_SUB_Goblin",
        best: &["LearnedLeaving"],
        why: "The most XP of the endings, and it leads to the celebration at camp.",
        how: &["Talk to everyone at the party before ending the night. Several companions only have those scenes there"],
        other: "",
    },
    Advice { quest: "DEN_Conflict_SUB_Murder", best: &["KaghaTurnedGood"], why: "Pays the same XP as killing her, and she lives.", how: &["Expose her with the proof from the swamp rather than taking Zevlor's side"], other: "" },
    Advice {
        quest: "DEN_Conflict_SUB_Halsin",
        best: &["RathRewarded"],
        why: "Rath points you to a hidden vault in the library, which is easy to walk past otherwise.",
        how: &["Free Halsin at the goblin camp and keep him alive in the fights", "Talk to Rath in the grove afterwards, before you long rest for the party"],
        other: "",
    },
    Advice {
        quest: "DEN_CapturedGoblin",
        best: &["Saved"],
        why: "Pays XP and a dagger from Sazza. It doesn't tie you to the goblins.",
        how: &["Get her out of the grove unseen, or the guards attack", "Do it before the goblin leaders are dead", "Speak up for her when Minthara wants her killed"],
        other: "Leaving her in the cage costs nothing but this reward.",
    },
    Advice { quest: "DEN_VoloAdventure", best: &["VoloCamp"], why: "He gives you a robe and stays at camp.", how: &["Free him at the goblin camp", "If you let him operate on your eye and don't stop him, you see invisible things for the rest of the game"], other: "" },
    Advice { quest: "DEN_HarpyMeal", best: &["MetMol"], why: "Mol is grateful when the boy lives, which helps with her other quests.", how: &["Mirkon has to survive the harpies, so kill the one luring him first", "Then visit Mol's hideout under the grove"], other: "" },
    Advice {
        quest: "DEN_IdolTheft",
        best: &["GaveIdol"],
        why: "Mol pays with the Ring of Protection, one of the best rings of act 1.",
        how: &["Ask Mol about it while the druids are still chanting. She doesn't offer the job after that", "Then stop the ritual: expose Kagha, bring Halsin back or beat the goblins", "Take the idol now, and give it to Mol before the tieflings leave", "Taking it during the ritual makes the druids attack the tieflings"],
        other: "Keeping the idol pays the same XP but no ring.",
    },
    Advice { quest: "DEN_SnakeCourt", best: &["ParentThankful"], why: "Arabella lives, her parents reward you, and she comes back in act 2.", how: &["Talk Kagha down as soon as you enter the inner grove", "Then find Komira and Locke yourself"], other: "" },
    Advice {
        quest: "HAG_HagSpawn",
        best: &["MayrinaAndReward"],
        why: "You get the hag's hair, which adds 1 to an ability for good, and Mayrina goes free. It also has the best approval of all the choices.",
        how: &["Get Ethel under 20% health and let her have a turn. That's when she offers a deal", "Ask for both the girl and the power. It's one check, easier for barbarians and fighters", "Save before the final blow. Killing her outright skips the deal", "Letting her live breaks a paladin's oath, for Ancients and Vengeance"],
        other: "If the check fails, taking the power means she keeps Mayrina.",
    },
    Advice {
        quest: "PLA_ZhentShipment",
        best: &["Rewarded_ZhentReturned"],
        why: "Pays the best of the endings and opens the Zhentarim's shop.",
        how: &["Save Rugan and Olly from the gnolls", "Don't open the chest", "Bring it to Zarys in the hideout"],
        other: "Opening the chest keeps the Iron Flask, but there's a spectator inside that attacks everyone near it.",
    },
    Advice {
        quest: "FOR_UnfortunateGnome",
        best: &["GnomeToCamp", "GnomeNotToCamp"],
        why: "Barcus has something to do in every act, so losing him here closes a lot. Both of these pay the same.",
        how: &["Pull the brake lever in the windmill. The other one throws him off"],
        other: "",
    },
    Advice {
        quest: "FOR_IncompleteMasterwork",
        best: &["ObtainedGreatsword", "ObtainedDagger", "ObtainedSickle"],
        why: "All three pay the same, so pick the weapon somebody will use.",
        how: &["The sussur bark is on the big glowing tree in the Underdark", "The recipe and the forge are under the blacksmith's in the Blighted Village"],
        other: "",
    },
    Advice {
        quest: "FOR_DangerousBook",
        best: &["FinishedTome"],
        why: "Reading it gives a spell now, and finishing it in act 3 gives a much stronger one. A destroyed book gives neither.",
        how: &["The book needs the dark amethyst from the spiders' cave under the village", "Reading takes several checks that get harder, so use your best Wisdom", "Keep the book until act 3"],
        other: "Destroying it pays the same XP now.",
    },
    Advice { quest: "CHA_LaezelRecruit", best: &["Recruited"], why: "A strong fighter from the first hour, and the crèche makes most sense with her along.", how: &["She's in a cage north of the crash site. The tieflings there can be talked away"], other: "" },
    Advice { quest: "UND_MyconidCircle", best: &["GotReward"], why: "Opens the sovereign's treasure room, and the circle stays a safe place with traders.", how: &["Kill the duergar at the beach, then talk to Sovereign Spaw"], other: "" },
    Advice {
        quest: "UND_LoneDuergar",
        best: &[],
        why: "Keep the boots. They're the Boots of Speed, better than either reward for giving them back.",
        how: &["Cure Thulla at the myconid circle", "Promise to help her people and she hands them over, with nobody minding", "Taking them without the promise costs approval with Wyll and Karlach"],
        other: "Returning them pays XP and a choice of armour or a ring.",
    },
    Advice { quest: "UND_DuergarPoison", best: &["GnomeCured"], why: "Gale, Wyll and Karlach like it, and it's how you get to keep the Boots of Speed.", how: &["An antidote or a potion that cures poison is enough. Don't spend the noblestalk on her"], other: "" },
    Advice {
        quest: "UND_BroodingSovereign",
        best: &["RefusedCircle"],
        why: "Pays the same XP as helping Glut, and Spaw's circle stays alive for its own reward.",
        how: &["Take Glut along against the duergar if you like, then refuse when he wants Spaw dead"],
        other: "Helping him gives a pair of gloves that build up frost.",
    },
    Advice { quest: "UND_MushroomHunter", best: &["ReportedToDerryth_BaelenIsAlive"], why: "The only ending that comes with an item.", how: &["The mushrooms around Baelen explode. Jump or teleport to his bag and throw it to him: it has Scrolls of Misty Step, and he gets out by himself", "The noblestalk grows in the same field, so take it while you're there"], other: "" },
    Advice { quest: "UND_MyconidRevenge", best: &["Rewarded"], why: "Spaw gives an amulet for it.", how: &["Take Nere's head after killing him"], other: "Glut gives a different amulet if he leads the circle." },
    Advice {
        quest: "UND_CaveIn",
        best: &["FreedNere"],
        why: "Freeing him is the only way to save the gnomes trapped with him. You can still kill him right after.",
        how: &["Blow the rubble up with smokepowder", "Side with the gnomes once he's out, and take his head to the myconids"],
        other: "Staying on his side keeps the peace with the duergar and costs the gnomes their lives.",
    },
    Advice { quest: "UND_GnomeRescue", best: &["ThankedFreed_BarcusThulla", "ThankedFreed_Barcus"], why: "The gnomes live, and Barcus goes after Wulbren in act 2.", how: &["Needs Barcus saved from the windmill first", "Then tell Thulla about it for a bit more XP"], other: "" },
    Advice { quest: "UND_AdamantineForge", best: &["ItemPickedUp"], why: "Adamantine armour can't be crit, which makes it some of the best in act 1.", how: &["There's ore for two pieces", "Grym only takes damage while heated by the lava. Lure him under the hammer"], other: "" },
    Advice {
        quest: "GLO_Tadpole_SUB_Creche",
        best: &["UsedPurifier"],
        why: "Getting through every check in the machine makes illithid powers a bonus action for the rest of the game.",
        how: &["Go in yourself. Lae'zel fails every check unless you stop her", "Save first. Each failed check takes 2 from an ability until you use a mind flayer parasite"],
        other: "Skip it if you don't plan to use illithid powers.",
    },
    Advice {
        quest: "CRE_BloodOfLathander",
        best: &["AvoidedLathanderTrap"],
        why: "You get the legendary mace with no fight and the crèche stays standing.",
        how: &["Solve the ceremonial weapon puzzle in the monastery for the Dawnmaster's Crest", "Put the crest in the device next to the mace before you take it"],
        other: "The other ways out pay the same XP.",
    },
    Advice { quest: "CRE_Hatchery", best: &["GaveOwlBearEgg", "GaveOwlBearEgg_PaidUpfront"], why: "Same XP and reward as handing over the real egg, and you keep that one.", how: &["The owlbear egg is in the nest near the Blighted Village"], other: "" },
    Advice {
        quest: "PLA_PaladinsOfTyr",
        best: &[],
        why: "Side with Karlach. She's a companion with a long story, and the paladins aren't what they say they are.",
        how: &["Talk to her by the river before fighting her", "Then deal with Anders at the toll house"],
        other: "",
    },
];

/// (region code as in `quests::region`, quest or "", what happens)
// long resting is free, they said. nobody dies, they said
pub const TIMERS: &[(&str, &str, &str)] = &[
    ("CRA", "", "Shadowheart: talk to her on the beach before you camp, or she goes to the grove by herself"),
    ("CRA", "CHA_LaezelRecruit", "Lae'zel frees herself after a while if you leave her caged. There's one last chance at the mountain pass"),
    ("CHA", "CHA_Chapel", "Withers is gone from the ruins once you enter the goblin camp. He still comes to your camp"),
    ("DEN", "DEN_Conflict", "Going to the mountain pass or the Shadow-Cursed Lands ends the whole grove story as it stands. Finish it and hold the party first"),
    ("DEN", "DEN_SnakeCourt", "Arabella has to be saved before the goblins or the grove are dealt with"),
    ("DEN", "DEN_HarpyMeal", "Mirkon dies if you long rest after coming near the harpies' beach"),
    ("DEN", "", "Auntie Ethel's shop closes once you enter the swamp, so buy from her first"),
    ("DEN", "", "A bugbear kills Nadira above the grove unless you step in when you see her"),
    ("DEN", "", "Dark Urge only: the first long rest after crossing toward the village kills Alfira. If she's been knocked out it's someone else"),
    ("FOR", "FOR_UnfortunateGnome", "Barcus dies on the windmill once you go to Grymforge, the mountain pass or act 2"),
    ("FOR", "", "The owlbear is dead after one long rest if you've met it and left"),
    ("FOR", "", "Edowin's brother and sister leave if you go to camp or fast travel before talking to them"),
    ("FOR", "", "Aradin's band near the village leaves after a long rest or fast travel"),
    ("GOB", "DEN_CapturedGoblin", "Sazza dies when the goblin leaders do"),
    ("GOB", "DEN_Conflict_SUB_AoD", "Tell Minthara where the grove is and the leaders leave after one long rest"),
    ("GOB", "DEN_Conflict_SUB_Halsin", "Halsin dies in his cell if you go to the mountain pass or act 2 first"),
    ("GOB", "", "Smythin gets pushed into the spider pit in front of you unless you stop it"),
    ("PLA", "PLA_GrandDukeRescue", "Waukeen's Rest: a long rest or fast travel after you arrive kills everyone in the fire. Go with full health and spells"),
    ("PLA", "PLA_StuckHalfElf", "Benryn is in the same fire, and dies the same way"),
    ("PLA", "PLA_ZhentShipment", "Rugan and Olly die to the gnolls if you long rest after coming near their cave"),
    ("PLA", "PLA_PaladinsOfTyr", "Karlach is gone if you go to the mountain pass or act 2 without settling this"),
    ("PLA", "", "Githyanki patrol with Lae'zel: talk to them right away. Resting or fast travelling kills her, and going to the mountain pass first makes them vanish"),
    ("UND", "UND_CaveIn", "Nere and the gnomes die after two long rests, two trips out of Grymforge, or one of each, counted from when you talk to him"),
    ("UND", "UND_GnomeRescue", "The gnomes are on the same timer as Nere"),
    ("UND", "UND_DuergarPoison", "Thulla dies after three long rests"),
    // act 2, where resting is the enemy and so is the dark
    ("SCL", "HAV_FindRolan", "Once you find Rolan fighting the shadows, help him right away. He dies if you leave him to it"),
    ("SCL", "", "Free Dolly Thrice from the moonlantern before act 3, or she dies in there"),
    ("HAV", "", "Florrick leaves Last Light one long rest after you arrive. All that's left is a letter"),
    ("HAV", "SCL_LiftingTheCurse", "When Halsin opens the portal by the lake, keep it standing for four turns. If it falls he's gone, and the curse stays"),
    ("MOO", "HAV_SaveTieflingPrisoners", "Free the tieflings before you enter the Shadowfell at the end of the Gauntlet of Shar. After that they're lost"),
    ("MOO", "MOO_GnomeRescue", "Free Wulbren and the gnomes before you enter the Shadowfell. After that they're lost"),
    ("SHA", "", "Entering the Shadowfell is the point of no return: every act 1 area closes. Finish those and the Moonrise prison first"),
    ("COL", "", "The owlbear cub only joins you for good if its scenes at camp happened before this place, so take a few long rests in act 2"),
    // act 3, where the newspaper is the final boss
    ("WYR", "ORI_HighHarper", "Go to Danthelon's Dancing Axe with Jaheira before you enter the Lower City. Later on, the last real Harper there is dead"),
    ("WYR", "WYR_DevilishOx", "Take the ox into the Lower City yourself, as an apple in your bag. The quest closes if you go in without it"),
    ("WYR", "WYR_FreeFlorrick", "Florrick is executed on the fifth long rest after you learn about it, from a notice or from Ravengard"),
    ("LOW", "LOW_FindBhaalTemple_FollowMurders", "Step in at the wine festival the first time you come near it. Long rest instead and Cora Highberry is murdered"),
    ("LOW", "", "If you saved Cora before you ever met Devella, talk to Devella before you long rest, or she's gone"),
    ("LOW", "LOW_StopTheGazette", "After you talk to Ettvard Needle, stop the article before your next long rest. It ruins your name in the city"),
    ("IRN", "LOW_SaveGondians", "6 turns to get everyone out, 8 on Explorer, 5 on Tactician. Long rest before you go, and split up. It also closes if you finish Avenge the Ironhands first"),
    ("IRN", "LOW_SaveOmeluum", "Omeluum is in the Iron Throne too, on the same few turns as the Gondians"),
    ("IRN", "ORI_COM_Wyll_SUB_Duke", "Duke Ravengard can be in the Iron Throne too, on the same few turns as the Gondians"),
];

pub fn advice(quest: &str) -> Option<&'static Advice> {
    ADVICE.iter().find(|a| a.quest == quest)
}
