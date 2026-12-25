//! Hit chance and average damage of weapon attacks, by the d20 rules.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Edge {
    None,
    Advantage,
    Disadvantage,
}

/// (chance to hit, chance to crit). A 1 always misses, a crit always hits.
// 95% to hit means you will miss. The maths below is correct and also a liar
pub fn chances(bonus: i32, ac: i32, crit_from: i32, edge: Edge) -> (f64, f64) {
    let at_least = |n: i32| {
        let p = (21 - n.clamp(2, 21)) as f64 / 20.0;
        match edge {
            Edge::None => p,
            Edge::Advantage => 1.0 - (1.0 - p) * (1.0 - p),
            Edge::Disadvantage => p * p,
        }
    };
    let crit = at_least(crit_from);
    (at_least(ac - bonus).max(crit), crit)
}

/// Per attack. Dice are rolled twice on a crit, flat bonuses aren't.
// no goblins were averaged in the making of this function. they were rounded down
pub fn per_attack(dice: f64, flat: f64, hit: f64, crit: f64) -> f64 {
    hit * (dice + flat).max(0.0) + crit * dice
}

/// Splits "2d6+3" into its dice and flat averages.
pub fn halves(s: &str) -> Option<(f64, f64)> {
    let all = crate::text::average(s)?;
    let flat: f64 = s.replace(' ', "").replace('-', "+-").split('+').filter_map(|p| p.parse::<f64>().ok()).sum();
    Some((all - flat, flat))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn hit_chances() {
        // +5 against AC 15 needs a 10
        let (hit, crit) = chances(5, 15, 20, Edge::None);
        assert!(close(hit, 0.55) && close(crit, 0.05));
        let (hit, crit) = chances(5, 15, 20, Edge::Advantage);
        assert!(close(hit, 1.0 - 0.45 * 0.45) && close(crit, 1.0 - 0.95 * 0.95));
        let (hit, _) = chances(5, 15, 20, Edge::Disadvantage);
        assert!(close(hit, 0.55 * 0.55));
        // never better than 95%, never worse than the crit range
        assert!(close(chances(30, 10, 20, Edge::None).0, 0.95));
        assert!(close(chances(0, 40, 19, Edge::None).0, 0.10));
    }

    #[test]
    fn damage() {
        assert_eq!(halves("2d6+3"), Some((7.0, 3.0)));
        // 1d8+3 at 55% with 5% crits
        assert!(close(per_attack(4.5, 3.0, 0.55, 0.05), 0.55 * 7.5 + 0.05 * 4.5));
    }
}
