use gpui::{App, AppContext, Context, Entity};

use super::cone::{self, Cluster, Cone};
use crate::text;
use crate::widgets::TextInput;
use crate::workspace::Workspace;

pub(in crate::workspace) struct ConeForm {
    pub(super) name: Entity<TextInput>,
    pub(super) ra: Entity<TextInput>,
    pub(super) dec: Entity<TextInput>,
    pub(super) radius: Entity<TextInput>,
    pub(super) parallax: Entity<TextInput>,
    pub(super) ruwe: Entity<TextInput>,
    filled_parallax: Option<String>,
    pub(in crate::workspace) errors: Vec<String>,
}

impl ConeForm {
    pub(super) fn new(cx: &mut Context<Workspace>) -> ConeForm {
        let input = |label: &'static str, cx: &mut Context<Workspace>| {
            cx.new(|cx| TextInput::new(label, cx).labelled())
        };

        ConeForm {
            name: input(text::CLUSTER, cx),
            ra: input(text::CONE_RA, cx),
            dec: input(text::CONE_DEC, cx),
            radius: input(text::CONE_RADIUS, cx),
            parallax: input(text::CONE_PARALLAX, cx),
            ruwe: input(text::CONE_RUWE, cx),
            filled_parallax: None,
            errors: Vec::new(),
        }
    }

    pub(super) fn coordinates(&self) -> [&Entity<TextInput>; 5] {
        [
            &self.ra,
            &self.dec,
            &self.radius,
            &self.parallax,
            &self.ruwe,
        ]
    }

    pub(super) fn resolve(&mut self, cx: &mut App) -> Option<&'static Cluster> {
        let typed = self.name.read(cx).text().trim().to_string();
        let cluster = cone::resolve(&typed);

        self.clear(cx);
        if cluster.is_none() {
            self.errors.push(match typed.is_empty() {
                true => text::NO_CLUSTER.to_string(),
                false => text::unknown_cluster(&typed),
            });
            mark(&self.name, true, cx);
        }

        let cluster = cluster?;
        for (input, value) in [
            (&self.ra, cluster.ra.to_string()),
            (&self.dec, cluster.dec.to_string()),
            (&self.radius, cluster.radius.to_string()),
        ] {
            input.update(cx, |input, cx| input.set_text(&value, cx));
        }
        self.fill_parallax(cluster, cx);

        Some(cluster)
    }

    fn fill_parallax(&mut self, cluster: &Cluster, cx: &mut App) {
        let shown = self.parallax.read(cx).text().to_string();
        let filled = self.filled_parallax.take();

        let value = match cluster.parallax {
            Some(parallax) => parallax.to_string(),
            None if filled.as_deref() == Some(shown.as_str()) => String::new(),
            None => return,
        };

        self.parallax
            .update(cx, |input, cx| input.set_text(&value, cx));
        self.filled_parallax = cluster.parallax.map(|_| value);
    }

    pub(super) fn cone(&mut self, cx: &mut App) -> Option<Cone> {
        self.clear(cx);

        let ra = self.required(&self.ra.clone(), text::BAD_RA, cx, |ra| {
            (0.0..=360.0).contains(&ra)
        });
        let dec = self.required(&self.dec.clone(), text::BAD_DEC, cx, |dec| {
            (-90.0..=90.0).contains(&dec)
        });
        let radius = self.required(&self.radius.clone(), text::BAD_CONE_RADIUS, cx, |r| {
            r > 0.0 && r <= 180.0
        });
        let parallax = self.optional(&self.parallax.clone(), text::BAD_PARALLAX, cx, |_| true);
        let ruwe = self.optional(&self.ruwe.clone(), text::BAD_RUWE, cx, |ruwe| ruwe > 0.0);

        Some(Cone {
            ra: ra?,
            dec: dec?,
            radius: radius?,
            parallax: parallax?,
            ruwe: ruwe?,
        })
    }

    fn required(
        &mut self,
        input: &Entity<TextInput>,
        error: &'static str,
        cx: &mut App,
        ok: fn(f64) -> bool,
    ) -> Option<f64> {
        let value = cone::number(input.read(cx).text()).filter(|&value| ok(value));

        if value.is_none() {
            self.errors.push(error.to_string());
            mark(input, true, cx);
        }

        value
    }

    fn optional(
        &mut self,
        input: &Entity<TextInput>,
        error: &'static str,
        cx: &mut App,
        ok: fn(f64) -> bool,
    ) -> Option<Option<f64>> {
        if input.read(cx).text().trim().is_empty() {
            return Some(None);
        }

        self.required(input, error, cx, ok).map(Some)
    }

    fn clear(&mut self, cx: &mut App) {
        self.errors.clear();

        mark(&self.name, false, cx);
        for input in self.coordinates() {
            mark(input, false, cx);
        }
    }
}

fn mark(input: &Entity<TextInput>, wrong: bool, cx: &mut App) {
    input.update(cx, |input, cx| {
        input.set_error(wrong.then(|| text::CHECK_FIELD.into()), None, cx);
    });
}
