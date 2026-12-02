//! Shared vector icons for editor actions. Accessible names belong to the buttons.
use glory::{
    render::{GraphicPoint, GraphicProps, GraphicStroke, PathCommand, StrokeCap},
    style::{Length, PointerEvents, Style},
    ui::{graphic, Graphic},
};

#[derive(Clone, Copy)]
pub enum EditorIcon {
    New,
    Open,
    Save,
    Export,
    Undo,
    Redo,
    ZoomIn,
    ZoomOut,
    Fit,
    Agent,
    Send,
    Settings,
    Stop,
    NewChat,
    Check,
    Trash,
    Eye,
    EyeOff,
    Lock,
    Unlock,
    ChevronDown,
    ChevronRight,
    ObjectGroup,
    ObjectImage,
    ObjectClone,
    DragHandle,
}

impl EditorIcon {
    pub fn widget(self) -> Graphic {
        graphic().drawing(self.drawing()).style(Self::style())
    }

    pub fn style() -> Style {
        let side =
            f64::from(crate::appearance::EditorAppearance::current().tool_icon_size) * 2. / 3.;
        Style::new()
            .width(Length::Px(side))
            .height(Length::Px(side))
            .pointer_events(PointerEvents::None)
    }

    pub fn drawing(self) -> GraphicProps {
        let lines: &[&[(f64, f64)]] = match self {
            Self::New => &[
                &[
                    (12., 21.),
                    (5., 21.),
                    (5., 3.),
                    (14., 3.),
                    (19., 8.),
                    (19., 12.),
                ],
                &[(14., 3.), (14., 8.), (19., 8.)],
                &[(18., 14.), (18., 22.)],
                &[(14., 18.), (22., 18.)],
            ],
            Self::Open => &[
                &[
                    (3., 19.),
                    (3., 5.),
                    (9., 5.),
                    (11., 8.),
                    (19., 8.),
                    (19., 11.),
                ],
                &[(3., 19.), (6., 11.), (22., 11.), (19., 19.), (3., 19.)],
            ],
            Self::Save => &[
                &[
                    (4., 3.),
                    (17., 3.),
                    (21., 7.),
                    (21., 21.),
                    (3., 21.),
                    (3., 3.),
                    (4., 3.),
                ],
                &[(7., 3.), (7., 9.), (16., 9.), (16., 3.)],
                &[(7., 21.), (7., 14.), (17., 14.), (17., 21.)],
            ],
            Self::Export => &[
                &[(3., 14.), (3., 20.), (21., 20.), (21., 14.)],
                &[(12., 3.), (12., 15.)],
                &[(7., 10.), (12., 15.), (17., 10.)],
            ],
            Self::Undo | Self::Redo => &[
                &[(9., 4.), (3., 10.), (9., 16.)],
                &[(3., 10.), (14., 10.), (19., 12.), (21., 16.), (21., 20.)],
            ],
            Self::ZoomIn => &[&[(5., 12.), (19., 12.)], &[(12., 5.), (12., 19.)]],
            Self::ZoomOut => &[&[(5., 12.), (19., 12.)]],
            Self::Fit => &[
                &[(4., 9.), (4., 4.), (9., 4.)],
                &[(15., 4.), (20., 4.), (20., 9.)],
                &[(20., 15.), (20., 20.), (15., 20.)],
                &[(9., 20.), (4., 20.), (4., 15.)],
            ],
            Self::Agent => &[
                &[
                    (10., 3.),
                    (12.5, 9.5),
                    (19., 12.),
                    (12.5, 14.5),
                    (10., 21.),
                    (7.5, 14.5),
                    (1., 12.),
                    (7.5, 9.5),
                    (10., 3.),
                ],
                &[(20., 3.), (20., 9.)],
                &[(17., 6.), (23., 6.)],
            ],
            Self::Send => &[
                &[(3., 4.), (21., 12.), (3., 20.), (6., 12.), (3., 4.)],
                &[(6., 12.), (15., 12.)],
            ],
            Self::Settings => &[
                &[(4., 6.), (20., 6.)],
                &[(4., 12.), (20., 12.)],
                &[(4., 18.), (20., 18.)],
                &[(9., 4.), (9., 8.)],
                &[(15., 10.), (15., 14.)],
                &[(8., 16.), (8., 20.)],
            ],
            Self::Stop => &[&[(6., 6.), (18., 6.), (18., 18.), (6., 18.), (6., 6.)]],
            Self::NewChat => &[
                &[
                    (14., 3.),
                    (3., 3.),
                    (3., 18.),
                    (7., 18.),
                    (7., 22.),
                    (12., 18.),
                    (21., 18.),
                    (21., 12.),
                ],
                &[(19., 2.), (19., 10.)],
                &[(15., 6.), (23., 6.)],
            ],
            Self::Check => &[&[(4., 12.), (9., 17.), (20., 6.)]],
            Self::Trash => &[
                &[(3., 6.), (21., 6.)],
                &[(9., 6.), (9., 3.), (15., 3.), (15., 6.)],
                &[(5., 6.), (6., 21.), (18., 21.), (19., 6.)],
                &[(10., 10.), (10., 17.)],
                &[(14., 10.), (14., 17.)],
            ],
            Self::Eye | Self::EyeOff => &[
                &[
                    (2., 12.),
                    (6., 7.),
                    (12., 5.),
                    (18., 7.),
                    (22., 12.),
                    (18., 17.),
                    (12., 19.),
                    (6., 17.),
                    (2., 12.),
                ],
                &[(9., 12.), (12., 9.), (15., 12.), (12., 15.), (9., 12.)],
            ],
            Self::Lock => &[
                &[(5., 10.), (19., 10.), (19., 21.), (5., 21.), (5., 10.)],
                &[
                    (8., 10.),
                    (8., 5.),
                    (10., 3.),
                    (14., 3.),
                    (16., 5.),
                    (16., 10.),
                ],
                &[(12., 14.), (12., 17.)],
            ],
            Self::Unlock => &[
                &[(5., 10.), (19., 10.), (19., 21.), (5., 21.), (5., 10.)],
                &[(8., 10.), (8., 5.), (10., 3.), (14., 3.), (16., 5.)],
                &[(12., 14.), (12., 17.)],
            ],
            Self::ChevronDown => &[&[(6., 9.), (12., 15.), (18., 9.)]],
            Self::ChevronRight => &[&[(9., 6.), (15., 12.), (9., 18.)]],
            Self::ObjectGroup => &[
                &[(3., 8.), (3., 3.), (8., 3.)],
                &[(16., 3.), (21., 3.), (21., 8.)],
                &[(21., 16.), (21., 21.), (16., 21.)],
                &[(8., 21.), (3., 21.), (3., 16.)],
                &[(8., 8.), (16., 8.), (16., 16.), (8., 16.), (8., 8.)],
            ],
            Self::ObjectImage => &[
                &[(3., 3.), (21., 3.), (21., 21.), (3., 21.), (3., 3.)],
                &[(3., 18.), (9., 12.), (13., 16.), (17., 11.), (21., 15.)],
                &[(7., 7.), (8., 7.), (8., 8.), (7., 8.), (7., 7.)],
            ],
            Self::ObjectClone => &[
                &[(8., 8.), (21., 8.), (21., 21.), (8., 21.), (8., 8.)],
                &[(16., 5.), (16., 3.), (3., 3.), (3., 16.), (5., 16.)],
            ],
            Self::DragHandle => &[
                &[(8., 5.), (8., 6.)],
                &[(16., 5.), (16., 6.)],
                &[(8., 11.), (8., 12.)],
                &[(16., 11.), (16., 12.)],
                &[(8., 17.), (8., 18.)],
                &[(16., 17.), (16., 18.)],
            ],
        };
        let mut commands: Vec<_> = lines
            .iter()
            .flat_map(|line| {
                line.iter().enumerate().map(move |(index, &(x, y))| {
                    let x = if matches!(self, Self::Redo) {
                        24. - x
                    } else {
                        x
                    };
                    let point = GraphicPoint::new(x, y);
                    if index == 0 {
                        PathCommand::Move(point)
                    } else {
                        PathCommand::Line(point)
                    }
                })
            })
            .collect();
        if matches!(self, Self::EyeOff) {
            commands.extend([
                PathCommand::Move(GraphicPoint::new(3., 3.)),
                PathCommand::Line(GraphicPoint::new(21., 21.)),
            ]);
        }
        GraphicProps {
            commands,
            stroke: Some(GraphicStroke {
                color: crate::appearance::editor_theme().foreground,
                width: 1.8,
                cap: StrokeCap::Round,
            }),
            ..Default::default()
        }
    }
}
