//! Puzzles and their answers. Where a script says what's right, the answer is
//! from there. The moon discs and the chess boards are solved, not looked up:
//! the guides couldn't agree on the discs. One of them opened nothing.

pub struct Puzzle {
    pub name: &'static str,
    pub act: &'static str,
    /// as `Place::area` and `Map::name` have them
    pub area: &'static str,
    pub map: &'static str,
    pub at: (i32, i32),
    /// what it's behind
    pub gives: &'static str,
    /// everything in these areas is behind it
    pub guards: &'static [&'static str],
    pub steps: &'static [&'static str],
    pub note: &'static str,
}

pub const PUZZLES: &[Puzzle] = &[
    Puzzle {
        name: "The hidden button in the crypt",
        act: "Act 1",
        area: "Dank Crypt",
        map: "Dank Crypt",
        at: (-298, -233),
        gives: "The room with Withers",
        guards: &[],
        steps: &["Press the button on the wall at X -298, Y -233"],
        note: "It takes a Perception check to see the button",
    },
    Puzzle {
        name: "Moon discs",
        act: "Act 1",
        area: "Defiled Temple",
        map: "Defiled Temple",
        at: (436, 55),
        gives: "A way down to the Underdark",
        guards: &[],
        steps: &["Turn the north disc twice", "Turn the east disc once", "Turn the west disc once", "Turn the south disc twice", "Turn the east disc once"],
        note: "Only from the way it starts. If you already turned some, reload, or go by the goal: dark moons on the south disc, full moons on the north one",
    },
    Puzzle {
        name: "Stained glass and four weapons",
        act: "Act 1",
        area: "Rosymorn Monastery",
        map: "Rosymorn Monastery Trail",
        at: (74, 72),
        gives: "The Dawnmaster's Crest, to take the Blood of Lathander without the trap",
        guards: &[],
        steps: &["Mace on the south-east altar (X 79, Y 67)", "Warhammer on the north-east altar (X 79, Y 77)", "Battleaxe on the south-west altar (X 69, Y 67)", "The longsword is already on the north-west one"],
        note: "Any mace, warhammer and battleaxe will do. They don't have to be the ceremonial ones",
    },
    Puzzle {
        name: "The two statues",
        act: "Act 1",
        area: "Inquisitor's Chamber",
        map: "Crèche Y'llek",
        at: (1330, -661),
        gives: "The way to the Blood of Lathander",
        guards: &[],
        steps: &["The statue at Y -665 is rusted. Break a grease bottle under it, or pass an Athletics check of 25", "Turn both statues until the wall at X 1323, Y -661 opens. They end up looking opposite ways"],
        note: "There's a grease bottle in the monastery at X 102, Y 69",
    },
    Puzzle {
        name: "The three paintings",
        act: "Act 2",
        area: "Reithwin Mausoleum",
        map: "Reithwin Mausoleum",
        at: (-280, -840),
        gives: "The Gauntlet of Shar",
        guards: &["Gauntlet of Shar"],
        steps: &["Press the button under Moonrise Towers (X -286, Y -849)", "Then under Grief (X -274, Y -849)", "Then under General (X -280, Y -829)"],
        note: "A wrong order sets off the traps in the floor",
    },
    Puzzle {
        name: "Riddle of the Night",
        act: "Act 2",
        area: "Silent Library",
        map: "Gauntlet of Shar",
        at: (-796, -755),
        gives: "The room with the Spear of Night",
        guards: &[],
        steps: &["Find the book Teachings of Loss: The Nightsinger in this library", "Put it on the plaque at X -796, Y -755"],
        note: "Any other book sets off the trap. The Knock spell on the door works too",
    },
    Puzzle {
        name: "The bank's poison room",
        act: "Act 3",
        area: "The Counting House",
        map: "Lower City",
        at: (-123, -172),
        gives: "The stairs to the vaults",
        guards: &[],
        steps: &["Don't step on the marble plates between the two gates", "Press the button behind the counter at X -123, Y -172 to turn them off"],
        note: "If a guard lets you pass, he presses it for you",
    },
    Puzzle {
        name: "The bank's big vault door",
        act: "Act 3",
        area: "The Counting House - Vaults",
        map: "The Counting House - Vaults",
        at: (-947, 781),
        gives: "The high security vaults, and Minsc",
        guards: &["The Counting House - High Security Vaults"],
        steps: &["The code is 1 3 5 6. The nine plates are laid out like a phone: 1 2 3 on top, 4 5 6, 7 8 9", "Ungroup the party, so nobody follows onto a wrong plate", "Put one character on 1 (X -944, Y 785)", "One on 3 (X -944, Y 778)", "One on 5 (X -947, Y 781)", "One on 6 (X -947, Y 778)"],
        note: "A wrong plate starts it over",
    },
    Puzzle {
        name: "The named doors under Sorcerous Sundries",
        act: "Act 3",
        area: "Sorcerous Vault",
        map: "Sorcerous Vault",
        at: (366, 997),
        gives: "The Annals of Karsus, and what Elminster's door hides",
        guards: &["Sorcerous Vault"],
        steps: &["To get in: use the Clasped Book in the shop at X 17, Y -76. It opens a portal", "For Karsus: Silverhand, then Abjuration, then Silver. Pull the lever there", "For Elminster: Silverhand, then Evocation, then Wish. Pull the lever there"],
        note: "Both ways are in the shop's own books, The Path to Karsus and The Path to Elminster",
    },
    Puzzle {
        name: "The bust and the hatch",
        act: "Act 3",
        area: "Devil's Fee",
        map: "Lower City",
        at: (-40, 21),
        gives: "The hatch to the cellar at X -36, Y 19",
        guards: &[],
        steps: &["Turn the bust three times"],
        note: "A fourth turn locks the hatch again",
    },
    Puzzle {
        name: "The sluice gate valves",
        act: "Act 3",
        area: "Abandoned Cistern",
        map: "Undercity and Sewers",
        at: (-207, 867),
        gives: "The way to the Stone Lord's hideout",
        guards: &[],
        steps: &["Turn the water valve (X -204, Y 866) first. It rises half as fast as the heat", "Turn the temperature valve (X -209, Y 867) after it", "Shut each one when its gauge is in the middle. Both have to be there at the same time", "Then open the gate with the valve at X -198, Y 865"],
        note: "Too high? The release valve at X -213, Y 866 starts it over. Fire damage on a valve heats it, cold cools it",
    },
    Puzzle {
        name: "The way into the Wyrmway",
        act: "Act 3",
        area: "Wyrm's Rock Prison",
        map: "Wyrm's Rock Prison",
        at: (35, -736),
        gives: "The Wyrmway",
        guards: &["The Wyrmway", "Dragon's Sanctum"],
        steps: &["Hit both dragon head torches (X 33 and X 38, Y -736) with lightning", "A spell, an arrow or a scroll will do. The wall between them opens"],
        note: "",
    },
    Puzzle {
        name: "Chamber of Justice",
        act: "Act 3",
        area: "Chamber of Justice",
        map: "The Wyrmway",
        at: (-911, -1023),
        gives: "One of the four trials",
        guards: &[],
        steps: &["Cast Remove Curse on the shadow over the paintings", "Take the painting of the cell (X -906, Y -1016)", "Put it in the empty frame at X -911, Y -1023"],
        note: "The hanging and freedom are both wrong",
    },
    Puzzle {
        name: "Chamber of Insight",
        act: "Act 3",
        area: "Chamber of Insight",
        map: "The Wyrmway",
        at: (-911, -969),
        gives: "One of the four trials",
        guards: &[],
        steps: &["Attack Suelto (X -911, Y -969)"],
        note: "Not Amaps and not Stedd",
    },
    Puzzle {
        name: "Chamber of Courage",
        act: "Act 3",
        area: "Chamber of Courage",
        map: "The Wyrmway",
        at: (-838, -1024),
        gives: "One of the four trials",
        guards: &[],
        steps: &["Pick up the blue torch", "Stay alive for four turns. You don't have to kill anything"],
        note: "",
    },
    Puzzle {
        name: "Chamber of Strategy: chess",
        act: "Act 3",
        area: "Chamber of Strategy",
        map: "The Wyrmway",
        at: (-850, -974),
        gives: "One of the four trials",
        guards: &[],
        steps: &[
            "You play white, and win in two moves. The board isn't always the same, so look at which row the enemy king is on and what's next to him",
            "He's on the back row with a pawn right in front of him: queen to the corner of his row (h8). He steps to e7, queen to d8",
            "He's in the corner (h8): queen takes the pawn two squares in front of him (h6). He steps to g8, queen takes the pawn on g7",
            "He's on the third row, and your rook is on his back row (f8): rook to g8. If he steps to h7, knight to f6. If his bishop takes the rook, queen to g7",
            "He's on the edge (h6) with your knight in front of him: queen to g7. He takes the knight, queen to h7",
        ],
        note: "a to h goes from left to right as white sees it, and 8 is the enemy's back row",
    },
];

/// The puzzle in front of an area.
pub fn before(area: &str) -> Option<usize> {
    PUZZLES.iter().position(|p| p.guards.contains(&area))
}

#[cfg(test)]
mod tests {
    /// Four discs with four moons each. Next to each other, two share one.
    #[test]
    fn moon_discs() {
        // north, east, west, south. 2 is full, 0 is dark, as in the script
        let mut m = [[2, 2, 2, 0], [0, 2, 2, 2], [2, 2, 0, 2], [2, 0, 2, 2]];
        let next = [[9, 1, 2, 9], [9, 9, 3, 0], [0, 3, 9, 9], [1, 9, 9, 2]];
        for d in [0, 0, 1, 2, 3, 3, 1usize] {
            m[d].rotate_left(1);
            for i in 0..4 {
                if next[d][i] != 9 {
                    m[next[d][i]][(i + 2) % 4] = m[d][i];
                }
            }
        }
        assert_eq!((m[0], m[3]), ([2; 4], [0; 4]));
    }
}
