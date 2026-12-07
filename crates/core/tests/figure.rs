use skytable_core::figure::{
    self, Axis, Bar, Body, Colour, Figure, Layout, Line, Note, Style, Swatch, Tick,
};

const BACKGROUND: Colour = [250, 250, 252, 255];
const BAR: Colour = [40, 90, 200, 255];
const CURVE: Colour = [200, 90, 20, 255];
const DOT: Colour = [20, 20, 30, 255];

fn style() -> Style {
    Style {
        small: 12.0,
        body: 14.0,
        background: BACKGROUND,
        rule: [230, 230, 235, 255],
        frame: [215, 215, 220, 255],
        tick: [170, 170, 180, 255],
        muted: [100, 100, 110, 255],
        ink: [40, 40, 50, 255],
    }
}

fn axis(title: &str) -> Axis {
    Axis {
        title: title.into(),
        ticks: vec![
            Tick {
                fraction: 0.0,
                label: "0".into(),
            },
            Tick {
                fraction: 1.0,
                label: "10".into(),
            },
        ],
    }
}

fn decoded(figure: &Figure) -> (u32, u32, Vec<u8>) {
    let mut bytes = Vec::new();
    figure::write_png(figure, &mut bytes).expect("an encoded figure");

    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .expect("a PNG header");
    let mut pixels = vec![0; reader.output_buffer_size().expect("a buffer size")];
    let info = reader.next_frame(&mut pixels).expect("a PNG frame");

    (info.width, info.height, pixels)
}

#[test]
fn draws_plots_into_a_png() {
    let layout = Layout::EXPORT;
    let area = layout.area();
    let (columns, rows) = layout.pixels();

    let mut dots = vec![[0; 4]; columns as usize * rows as usize];
    dots[10 * columns as usize + 10] = DOT;

    let bar = || Bar {
        from: 0.0,
        to: 0.5,
        height: 0.5,
        colour: BAR,
    };
    let curve = Line {
        points: vec![(0.0, 0.25), (0.5, 0.75), (1.0, 0.25)],
        width: 2.0,
        colour: CURVE,
    };

    let cases = [
        (
            "density image",
            Body::Density(dots),
            Vec::new(),
            (area.left + 5.25, area.top + 5.25),
            DOT,
        ),
        (
            "histogram bars",
            Body::Bars(vec![bar()]),
            Vec::new(),
            (area.left + area.width * 0.25, area.top + area.height * 0.9),
            BAR,
        ),
        (
            "a curve over the bars",
            Body::Bars(vec![bar()]),
            vec![curve],
            (area.left + area.width * 0.5, area.top + area.height * 0.25),
            CURVE,
        ),
    ];

    for (name, body, lines, (x, y), want) in cases {
        let figure = Figure {
            layout,
            title: "phot_g_mean_mag frente a bp_rp".into(),
            x: axis("bp_rp (mag)"),
            y: axis("phot_g_mean_mag (mag)"),
            body,
            lines,
            note: Some(Note {
                text: "μ = 0.535 · σ = 0.112".into(),
                colour: CURVE,
            }),
            legend: vec![Swatch {
                colour: BAR,
                label: "Seleccionadas".into(),
            }],
            caption: vec!["3 filas sin valor".into(), "3 sin valor".into()],
            style: style(),
        };

        let (width, height, pixels) = decoded(&figure);
        let at = |x: f32, y: f32| {
            let index =
                ((y * layout.scale) as usize * width as usize + (x * layout.scale) as usize) * 4;
            [
                pixels[index],
                pixels[index + 1],
                pixels[index + 2],
                pixels[index + 3],
            ]
        };
        let inked = pixels
            .chunks(4)
            .filter(|pixel| pixel[..3] != BACKGROUND[..3])
            .count();

        assert_eq!((width, height), (1600, 1200), "{name}: device pixels");
        assert_eq!(at(1.0, layout.height - 1.0), BACKGROUND, "{name}: margin");
        assert_eq!(at(x, y), want, "{name}: plot body");
        assert!(
            inked > 10_000,
            "{name}: text and axes drawn, {inked} pixels"
        );
    }
}
