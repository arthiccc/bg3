//! How the people of the game are related, in a word or two. Written by hand,
//! each with the line of the game that says so. A test looks every one up.

pub struct Bond {
    pub a: &'static str,
    pub b: &'static str,
    /// what b is to a
    pub b_is: &'static str,
    /// what a is to b
    pub a_is: &'static str,
    /// when it's no longer a spoiler
    pub act: &'static str,
    /// from a conversation or the journal
    pub proof: &'static str,
}

const fn bond(a: &'static str, b: &'static str, b_is: &'static str, a_is: &'static str, act: &'static str, proof: &'static str) -> Bond {
    Bond { a, b, b_is, a_is, act, proof }
}

// 59 relationships and at least 40 of them need therapy
// (Raphael has offered. do not sign it)
pub const BONDS: &[Bond] = &[
    bond("Isobel", "Ketheric Thorm", "father", "daughter", "Act 2", "Ketheric Thorm is - was - my father"),
    bond("Isobel", "Nightsong", "love of her life", "love of her life", "Act 2", "the love of my eternal life"),
    bond("Nightsong", "Ketheric Thorm", "held her captive", "his captive", "Act 2", "have I been Ketheric's captive"),
    bond("Hope", "Korrilla", "sister", "sister", "Act 3", "My dearest sister Korrilla"),
    bond("Korrilla", "Raphael", "master", "servant", "Act 3", "Raphael's servant Korrilla"),
    bond("Yurgir", "Raphael", "bound by his contract", "bound by contract", "Act 2", "penned by that deceitful slug Raphael"),
    bond("Mol", "Raphael", "patron", "made a deal with him", "Act 2", "Raphael was my patron"),
    bond("Wyll", "Duke Ulder Ravengard", "father", "son", "Act 2", "Duke Ravengard is my father"),
    bond("Wyll", "Mizora", "patron", "her warlock", "Act 1", "the moment I pacted myself to Mizora"),
    bond("Karlach", "Lord Enver Gortash", "boss who betrayed her", "worked for him", "Act 2", "Gortash was Karlach's former boss"),
    bond("Astarion", "Cazador Szarr", "master", "vampire spawn", "Act 2", "sired and raised by the vampire Cazador"),
    bond("Astarion", "Dalyria", "fellow vampire spawn", "fellow vampire spawn", "Act 3", "two of his fellow vampire spawn, Dalyria and Petras"),
    bond("Astarion", "Pale Petras", "fellow vampire spawn", "fellow vampire spawn", "Act 3", "two of his fellow vampire spawn, Dalyria and Petras"),
    bond("Astarion", "Aurelia", "fellow vampire spawn", "fellow vampire spawn", "Act 3", "Seven spawn, seven sigils"),
    bond("Astarion", "Gandrel", "hunting him", "the one he hunts", "Act 1", "I hunt a vampire spawn called Astarion"),
    bond("Gandrel", "Ulma", "leader of his tribe", "from her tribe", "Act 3", "leader of my tribe"),
    bond("Shadowheart", "Arnell Hallowleaf", "father", "daughter", "Act 3", "Wait, Arnell. Don't you see? Our daughter's not a little girl"),
    bond("Shadowheart", "Emmeline Hallowleaf", "mother", "daughter", "Act 3", "Shadowheart. Our daughter. It suits you"),
    bond("Arnell Hallowleaf", "Emmeline Hallowleaf", "partner", "partner", "Act 3", "Wait, Arnell. Don't you see? Our daughter's not a little girl"),
    bond("Shadowheart", "Viconia DeVir", "Mother Superior", "from her cloister", "Act 3", "Mother Superior of the Sharran cloister"),
    bond("Gale", "Tara the Tressym", "his tressym", "her wizard", "Act 1", "I speak of Tara, my tressym"),
    bond("Lae'zel", "Vlaakith", "queen", "serves her", "Act 1", "unable to fulfil Queen Vlaakith's command"),
    bond("Kith'rak Voss", "Orpheus", "prince", "loyal knight", "Act 3", "Orpheus - my prince"),
    bond("Orpheus", "Vlaakith", "betrayed him", "the heir she betrayed", "Act 3", "Prince of the Comet, the True Heir! He knew Vlaakith's treachery"),
    bond("Jaheira", "Minsc", "old friend", "old friend", "Act 2", "Minsc is an old friend - perhaps my oldest"),
    bond("Halsin", "Thaniel", "childhood friend", "childhood friend", "Act 2", "Nature was my very first friend"),
    bond("Halsin", "Kagha", "took his place", "the First Druid she replaced", "Act 1", "Halsin is gone - I am First Druid now"),
    bond("Halsin", "Nettie", "apprentice", "master", "Act 1", "apprentice healer... to Master Halsin"),
    bond("Mayrina", "Connor Vinderblad", "husband", "wife", "Act 1", "Could this resurrect Mayrina's husband"),
    bond("Mayrina", "Demir", "brother", "sister", "Act 1", "It's our sister - Mayrina"),
    bond("Mayrina", "Johl", "brother", "sister", "Act 1", "It's our sister - Mayrina"),
    bond("Demir", "Johl", "brother", "brother", "Act 1", "It's our sister - Mayrina"),
    bond("Mayrina", "Auntie Ethel", "promised her the baby", "made a deal with her", "Act 1", "Auntie Ethel promised to give this child a good life"),
    bond("Barcus Wroot", "Wulbren Bongle", "old friend", "old friend", "Act 1", "his old friend Wulbren"),
    bond("Arabella", "Komira", "mother", "daughter", "Act 1", "She locked up our daughter"),
    bond("Arabella", "Locke", "father", "daughter", "Act 1", "It's our daughter. Kagha locked her up"),
    bond("Komira", "Locke", "partner", "partner", "Act 1", "It's our daughter. Kagha locked her up"),
    bond("Orin", "Sarevok Anchev", "grandfather, and secretly her father", "granddaughter, and secretly his daughter", "Act 3", "My granddaughter, Orin"),
    bond("Lord Enver Gortash", "Ketheric Thorm", "ally", "ally", "Act 2", "So Ketheric was ready to betray our alliance"),
    bond("Lord Enver Gortash", "Orin", "ally who turned on him", "ally she turned on", "Act 3", "With Ketheric gone, Orin proved treacherous"),
    bond("Cal", "Lia", "sister", "brother", "Act 1", "Rolan's right, sis"),
    // not by blood, he says so when he's dead
    bond("Rolan", "Cal", "adoptive brother", "adoptive brother", "Act 1", "All I care about is getting my brother and sister back"),
    bond("Rolan", "Lia", "adoptive sister", "adoptive brother", "Act 1", "All I care about is getting my brother and sister back"),
    bond("Rolan", "Lorroakan", "master", "apprentice", "Act 1", "You are looking at Lorroakan's newest apprentice"),
    bond("Alfira", "Lakrissa", "partner", "partner", "Act 3", "looking after my girl, Alfira"),
    bond("Oskar Fevras", "Lady Jannath", "wife", "husband", "Act 3", "His wife, Lady Jannath"),
    bond("Oskar Fevras", "Kerri Evenfield", "earlier love", "earlier love", "Act 3", "I know Oskar loved another when we met"),
    bond("Derryth Bonecloak", "Baelen Bonecloak", "husband", "wife", "Act 1", "told us about her husband Baelen"),
    bond("Thisobald Thorm", "Ketheric Thorm", "calls him father", "calls him father", "Act 2", "Father Ketheric created"),
    bond("Balthazar", "Ketheric Thorm", "the general he advises", "advisor", "Act 2", "General Thorm's advisor, Balthazar"),
    bond("Disciple Z'rell", "Ketheric Thorm", "the general she serves", "serves him", "Act 2", "By serving General Thorm"),
    bond("Ansur", "The Emperor", "killed him", "killed by him", "Act 3", "I killed Ansur out of necessity"),
    bond("Vanra", "Lora", "mother", "daughter", "Act 3", "My daughter Vanra, my little girl"),
    bond("Mattis", "Mol", "boss", "works for her", "Act 1", "She's my... boss, I guess"),
    bond("Danis", "Bex", "lover", "lover", "Act 2", "her lover, Danis"),
    bond("Blurg", "Omeluum", "colleague", "colleague", "Act 1", "His colleague, a mind flayer named Omeluum"),
    bond("Cora Highberry", "Roger Highberry", "husband", "wife", "Act 3", "this is my husband, Roger"),
    bond("Thrumbo", "Mystic Carrion", "master", "servant", "Act 3", "one of his zombie servants, Thrumbo"),
    bond("Dribbles the Clown", "Lucretious", "runs his circus", "her star clown", "Act 3", "Find my Dribbles"),
];
