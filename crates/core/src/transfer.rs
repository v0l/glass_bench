#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Transfer {
    Sdr,
    Pq,
    Hlg,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_three_transfers_are_distinct() {
        assert_ne!(Transfer::Sdr, Transfer::Pq);
        assert_ne!(Transfer::Pq, Transfer::Hlg);
    }
}
