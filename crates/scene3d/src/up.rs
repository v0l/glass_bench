use super::V3;
#[cfg(feature = "gltf")]
use super::{IDENTITY, Placement};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Up {
    #[default]
    Z,
    Y,
}

impl Up {
    pub fn axis(self) -> V3 {
        self.turned_from_z_up([0.0, 0.0, 1.0])
    }

    pub fn turned_from_z_up(self, v: V3) -> V3 {
        match self {
            Up::Z => v,
            Up::Y => [v[0], v[2], -v[1]],
        }
    }

    pub fn to_z_up(self, v: V3) -> V3 {
        match self {
            Up::Z => v,
            Up::Y => [v[0], -v[2], v[1]],
        }
    }

    #[cfg(feature = "gltf")]
    pub(super) fn turned_from_y_up(self) -> Placement {
        let mut out = IDENTITY;
        for (column, axis) in out.as_chunks_mut::<4>().0.iter_mut().zip([
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
        ]) {
            column[..3].copy_from_slice(&self.turned_from_z_up(Up::Y.to_z_up(axis)));
        }
        out
    }

    pub(super) fn flag(self) -> f32 {
        match self {
            Up::Z => 0.0,
            Up::Y => 1.0,
        }
    }
}
