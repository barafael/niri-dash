//! The planner's tiles: the machines a floor can have, a closed set as niri-dash's widgets are.
//! One cell is a metre. Each machine's footprint is the floor it takes, fence and operator space
//! included, and the affinities are how much material goes between two kinds.

use crate::MachineKind;
use niri_dash_board::{Footprint, KindInfo, Tile};
use strum::{AsRefStr, EnumString, IntoStaticStr, VariantArray};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, EnumString, AsRefStr, IntoStaticStr, VariantArray,
)]
#[strum(serialize_all = "kebab-case")]
pub enum Machine {
    Rack,
    Lathe,
    Mill,
    Press,
    RobotCell,
    Assembly,
    Conveyor,
    PaintBooth,
    Inspection,
    /// A column of the hall: it holds the roof up, so it is pinned where it stands.
    Pillar,
}

/// Where a machine is in the flow; [`niri_dash_board::autolayout`] keeps a group together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stage {
    Stock,
    Machining,
    Forming,
    Joining,
    Finishing,
    Building,
}

const fn machine(
    title: &'static str,
    hint: &'static str,
    description: &'static str,
    group: Stage,
    rows: &'static [&'static str],
) -> KindInfo<Machine> {
    // The size is the footprint's; check_kinds holds the two together.
    let size = (rows[0].len() as i32, rows.len() as i32);
    KindInfo {
        title,
        hint,
        description,
        default_size: size,
        min_size: size,
        max_size: size,
        group,
        can_be_round: false,
        starts_round: false,
        settings: &[],
        icon: "",
        footprint: Footprint::Fixed(rows),
    }
}

impl Tile for Machine {
    type Group = Stage;
    type Opt = ();
    type Settings = ();

    const ALL: &'static [Machine] = Machine::VARIANTS;

    const AFFINITIES: &'static [(&'static [Machine], f32)] = {
        use Machine::*;
        &[
            (&[Rack, Lathe], 0.6),
            (&[Rack, Mill], 0.5),
            (&[Rack, Press], 0.6),
            (&[Lathe, Mill], 0.9),
            (&[Mill, Inspection], 0.6),
            (&[Press, RobotCell], 0.9),
            (&[RobotCell, Assembly], 0.8),
            (&[Lathe, Assembly], 0.5),
            (&[Conveyor, Assembly], 0.7),
            (&[Conveyor, PaintBooth], 0.6),
            (&[Assembly, PaintBooth], 0.6),
            (&[PaintBooth, Inspection], 0.6),
            // Sparks next to wet paint; a press's thump next to the measuring table.
            (&[RobotCell, PaintBooth], -0.6),
            (&[Press, Inspection], -0.5),
        ]
    };

    fn info(self) -> &'static KindInfo<Machine> {
        use Machine::*;
        match self {
            Rack => {
                const {
                    &machine(
                        "Rack",
                        "rk",
                        "Bar stock and sheet",
                        Stage::Stock,
                        &["XXXXXX", "XXXXXX"],
                    )
                }
            }
            Lathe => {
                const {
                    &machine(
                        "Lathe",
                        "la",
                        "Turning, with a chip conveyor",
                        Stage::Machining,
                        &["XXXX", "XXXX"],
                    )
                }
            }
            Mill => {
                const {
                    &machine(
                        "Mill",
                        "mi",
                        "5-axis machining centre",
                        Stage::Machining,
                        &["XXX", "XXX", "XXX"],
                    )
                }
            }
            Press => {
                const {
                    &machine(
                        "Press",
                        "pr",
                        "Stamping, the die cart out front",
                        Stage::Forming,
                        &["XXX", "XXX", "XXX", ".X."],
                    )
                }
            }
            RobotCell => {
                const {
                    &machine(
                        "Robot cell",
                        "ro",
                        "Welding, fenced in an L",
                        Stage::Joining,
                        &["XXXX", "XXXX", "XX..", "XX.."],
                    )
                }
            }
            Assembly => {
                const {
                    &machine(
                        "Assembly",
                        "as",
                        "A U of stations, the operator inside",
                        Stage::Joining,
                        &["XXXXX", "XX.XX", "XX.XX"],
                    )
                }
            }
            Conveyor => {
                const {
                    &machine(
                        "Conveyor",
                        "co",
                        "Six metres of belt",
                        Stage::Joining,
                        &["XXXXXX"],
                    )
                }
            }
            PaintBooth => {
                const {
                    &machine(
                        "Paint booth",
                        "pa",
                        "Spray booth",
                        Stage::Finishing,
                        &["XXXXX", "XXXXX", "XXXXX"],
                    )
                }
            }
            Inspection => {
                const {
                    &machine(
                        "Inspection",
                        "in",
                        "Measuring table",
                        Stage::Finishing,
                        &["XX", "XX"],
                    )
                }
            }
            Pillar => {
                const {
                    &machine(
                        "Pillar",
                        "pl",
                        "A column of the hall",
                        Stage::Building,
                        &["X"],
                    )
                }
            }
        }
    }

    fn name(self) -> &'static str {
        self.into()
    }
}

/// The kind as the UI's enum.
pub fn to_ui(m: Machine) -> MachineKind {
    use Machine::*;
    match m {
        Rack => MachineKind::Rack,
        Lathe => MachineKind::Lathe,
        Mill => MachineKind::Mill,
        Press => MachineKind::Press,
        RobotCell => MachineKind::RobotCell,
        Assembly => MachineKind::Assembly,
        Conveyor => MachineKind::Conveyor,
        PaintBooth => MachineKind::PaintBooth,
        Inspection => MachineKind::Inspection,
        Pillar => MachineKind::Pillar,
    }
}

/// The kind of the UI's enum.
pub fn from_ui(m: MachineKind) -> Machine {
    use Machine::*;
    match m {
        MachineKind::Rack => Rack,
        MachineKind::Lathe => Lathe,
        MachineKind::Mill => Mill,
        MachineKind::Press => Press,
        MachineKind::RobotCell => RobotCell,
        MachineKind::Assembly => Assembly,
        MachineKind::Conveyor => Conveyor,
        MachineKind::PaintBooth => PaintBooth,
        MachineKind::Inspection => Inspection,
        MachineKind::Pillar => Pillar,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_machines_are_sound() {
        assert_eq!(
            niri_dash_board::check_kinds::<Machine>(),
            Vec::<String>::new()
        );
    }

    #[test]
    fn the_ui_has_every_machine() {
        for &m in Machine::ALL {
            assert_eq!(from_ui(to_ui(m)), m);
        }
    }
}
