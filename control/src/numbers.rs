// SPDX-License-Identifier: AGPL-3.0-only
//! The one home of the casts from seconds to the whole numbers of the
//! protocols of the players. Both saturate, and NaN gives 0.

/// The whole part of the value, at least 0
#[expect(clippy::cast_possible_truncation, reason = "the cast saturates, which is the wanted result")]
pub(crate) fn whole(value: f64) -> u64 {
    value as u64
}

/// The whole part of the value, with its sign
#[expect(clippy::cast_possible_truncation, reason = "the cast saturates, which is the wanted result")]
pub(crate) fn whole_signed(value: f64) -> i64 {
    value as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saturates_at_the_ends() {
        assert_eq!(whole(90.7), 90);
        assert_eq!(whole(-1.0), 0);
        assert_eq!(whole(f64::NAN), 0);
        assert_eq!(whole_signed(-1.5), -1);
        assert_eq!(whole_signed(f64::INFINITY), i64::MAX);
    }
}
