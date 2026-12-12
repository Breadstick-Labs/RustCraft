use eframe::egui::{self, Color32, Painter, Pos2, Rect, Shape, Stroke};

pub(super) fn paint(
    painter: &Painter,
    viewport: Rect,
    held: Option<rustcraft_survival::Stack>,
    pose: Option<u8>,
    skin: egui::TextureId,
    swing: f32,
) {
    let scale = (viewport.height() / 560.)
        .min(viewport.width() / 650.)
        .clamp(0.45, 2.);
    let arc = (swing * std::f32::consts::PI).sin();
    let corner = viewport.right_bottom()
        - egui::vec2(
            240. + 76. * arc,
            272. + 20. * arc + 27. * (swing * std::f32::consts::TAU).sin(),
        ) * scale;
    let point = |x: f32, y: f32| corner + egui::vec2(x, y) * scale;
    let outline = Color32::from_rgb(40, 32, 32);
    let wood = Color32::from_rgb(169, 112, 64);
    let leather = Color32::from_rgb(94, 58, 48);
    let line = |a, b, width, color| {
        painter.line_segment([a, b], Stroke::new(width * scale, color));
    };
    let polygon = |points: Vec<Pos2>, color| {
        painter.add(Shape::convex_polygon(
            points,
            color,
            Stroke::new(scale, outline),
        ));
    };
    let Some(item) = held
        .map(|stack| stack.id)
        .filter(|&id| rustcraft_survival::life::combat::holdable(id))
    else {
        // The visible wrist uses the same arm and sleeve as the world model.
        let mut mesh = egui::Mesh::with_texture(skin);
        let a = point(93., 173.);
        let b = point(131., 140.);
        let c = point(169., 154.);
        let d = point(131., 189.);
        let end = egui::vec2(130., 141.) * scale;
        let uv = |x: f32, y: f32, h: f32| {
            Rect::from_min_size(egui::pos2(x / 64., y / 64.), egui::vec2(4., h) / 64.)
        };
        for offset in [0., 16.] {
            crate::item_art::quad(&mut mesh, [a, b, c, d], uv(48., 16. + offset, 4.), 255);
            crate::item_art::quad(
                &mut mesh,
                [a + end, d + end, d, a],
                uv(40., 20. + offset, 12.),
                170,
            );
            crate::item_art::quad(
                &mut mesh,
                [d + end, c + end, c, d],
                uv(44., 20. + offset, 12.),
                230,
            );
        }
        painter.add(mesh);
        if let Some(stack) = held {
            crate::item_art::icon(
                painter,
                Rect::from_min_max(point(53., 67.), point(172., 186.)),
                stack,
            );
        }
        return;
    };
    if item == 261 {
        let draw = f32::from(pose.unwrap_or(1).saturating_sub(1)) / 20.;
        let tip = point(65. + 16. * draw, 22. + 8. * draw);
        let base = point(192. + 10. * draw, 246. - 10. * draw);
        let grip = point(106., 150.);
        let limbs = [
            tip,
            point(74., 62.),
            point(76., 91.),
            grip,
            point(129., 194.),
            point(160., 225.),
            base,
        ];
        let nock = point(129. + 62. * draw, 134. + 24. * draw);
        line(tip, nock, 2., Color32::LIGHT_GRAY);
        line(nock, base, 2., Color32::LIGHT_GRAY);
        for pair in limbs.windows(2) {
            line(pair[0], pair[1], 9., outline);
        }
        for pair in limbs.windows(2) {
            line(pair[0], pair[1], 6., wood);
        }
        line(point(97., 133.), point(116., 168.), 10., leather);
        if pose.is_some() {
            let head = point(17. + 22. * draw, 92. + 10. * draw);
            line(head, nock, 3.5, wood);
            polygon(
                vec![
                    head - egui::vec2(7., 3.) * scale,
                    head + egui::vec2(11., -1.) * scale,
                    head + egui::vec2(7., 8.) * scale,
                ],
                Color32::from_gray(181),
            );
            line(
                nock - egui::vec2(12., 3.) * scale,
                nock,
                7.,
                Color32::from_gray(208),
            );
        }
        polygon(
            vec![
                point(103., 144.),
                point(120., 141.),
                point(246., 247.),
                point(246., 284.),
                point(216., 284.),
                point(103., 170.),
            ],
            Color32::from_rgb(119, 78, 59),
        );
    } else {
        let guard = pose == Some(0);
        let hilt = point(152., 204.);
        let axis = if guard {
            egui::vec2(-0.9, -0.44)
        } else {
            egui::vec2(-0.42, -0.91)
        };
        let side = egui::vec2(-axis.y, axis.x);
        let p = |along: f32, width: f32| hilt + (axis * along + side * width) * scale;
        let steel = match item {
            268 => wood,
            272 => Color32::from_gray(148),
            283 => Color32::from_rgb(239, 192, 69),
            276 => Color32::from_rgb(63, 199, 183),
            _ => Color32::from_gray(207),
        };
        polygon(
            vec![
                p(3., -9.),
                p(137., -8.),
                p(158., 0.),
                p(137., 9.),
                p(3., 10.),
            ],
            steel,
        );
        polygon(
            vec![p(3., 0.), p(158., 0.), p(137., 9.), p(3., 10.)],
            steel.gamma_multiply(0.72),
        );
        line(p(-35., 0.), p(0., 0.), 13., leather);
        line(p(0., -20.), p(0., 21.), 10., outline);
        line(p(0., -18.), p(0., 19.), 6., wood);
        polygon(
            vec![
                p(-31., -8.),
                p(-8., -9.),
                point(246., 257.),
                point(246., 284.),
                point(213., 284.),
            ],
            Color32::from_rgb(119, 78, 59),
        );
    }
}
