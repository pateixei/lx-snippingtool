//! Módulo: `geometry_tests`
//! Objetivos: Testes de aceite da conversão de coordenadas e da extração de regiões (entrega 1A).
//! Principais itens: testes de `ViewportTransform`, `PixelRegion` e `GeometryError`.
//! Última alteração: 2026-12-19

use lx_snip_core::geometry::{GeometryError, PixelRegion, PixelSize, Rotation, ViewportTransform};
use lx_snip_core::platform::CapturedImage;
use lx_snip_core::scene::{Point, Rect};

/// Monta uma transformação válida para os testes.
/// Input: viewport e dimensões da fonte | Output: `ViewportTransform`.
fn transform(viewport: Rect, width: u32, height: u32) -> ViewportTransform {
    ViewportTransform::new(viewport, PixelSize { width, height }).unwrap()
}

/// Resume uma região como tupla.
/// Input: `PixelRegion` | Output: `(x, y, width, height)`.
fn bounds(region: &PixelRegion) -> (u32, u32, u32, u32) {
    (region.x, region.y, region.width, region.height)
}

/// Cria uma imagem em que cada pixel codifica a própria posição.
/// Input: dimensões | Output: `CapturedImage` opaca.
fn coded_image(width: u32, height: u32) -> CapturedImage {
    let mut rgba = Vec::new();
    for y in 0..height {
        for x in 0..width {
            rgba.extend_from_slice(&[x as u8, y as u8, 7, 255]);
        }
    }
    CapturedImage {
        rgba,
        width,
        height,
        outputs: vec![],
    }
}

#[test]
fn scale_125_matches_the_plan_example() {
    let t = transform(Rect::new(0.0, 0.0, 1536.0, 864.0), 1920, 1080);
    let region = t.map_rect(Rect::new(8.0, 12.0, 100.0, 40.0)).unwrap();
    assert_eq!(bounds(&region), (10, 15, 125, 50));
    assert_eq!(region.polygon, None);
}

#[test]
fn fractional_edges_expand_outwards() {
    let t = transform(Rect::new(0.0, 0.0, 1280.0, 720.0), 1920, 1080);
    let region = t.map_rect(Rect::new(3.0, 3.0, 10.0, 10.0)).unwrap();
    assert_eq!(bounds(&region), (4, 4, 16, 16));
}

#[test]
fn round_trip_at_scale_175_does_not_grow() {
    let t = transform(Rect::new(0.0, 0.0, 1_097.142_8, 617.142_8), 1920, 1080);
    let a = t.pixel_to_local(Point::new(7.0, 9.0));
    let b = t.pixel_to_local(Point::new(301.0, 203.0));
    let region = t
        .map_rect(Rect::new(a.x, a.y, b.x - a.x, b.y - a.y))
        .unwrap();
    assert_eq!(bounds(&region), (7, 9, 294, 194));
}

#[test]
fn inverted_drag_is_normalized() {
    let t = transform(Rect::new(0.0, 0.0, 100.0, 100.0), 200, 200);
    let region = t.map_rect(Rect::new(30.0, 40.0, -20.0, -30.0)).unwrap();
    assert_eq!(bounds(&region), (20, 20, 40, 60));
}

#[test]
fn letterbox_offset_is_discounted_and_clamped() {
    let t = transform(Rect::new(0.0, 60.0, 800.0, 450.0), 1600, 900);
    let region = t.map_rect(Rect::new(-10.0, 0.0, 20.0, 70.0)).unwrap();
    assert_eq!(bounds(&region), (0, 0, 20, 20));
    assert_eq!(
        t.map_rect(Rect::new(0.0, 0.0, 800.0, 50.0)),
        Err(GeometryError::EmptySelection)
    );
}

#[test]
fn zero_area_and_non_finite_input_are_rejected() {
    let t = transform(Rect::new(0.0, 0.0, 100.0, 100.0), 100, 100);
    assert_eq!(
        t.map_rect(Rect::new(5.0, 5.0, 0.0, 10.0)),
        Err(GeometryError::EmptySelection)
    );
    assert_eq!(
        t.map_rect(Rect::new(f32::NAN, 0.0, 10.0, 10.0)),
        Err(GeometryError::NonFinite)
    );
    let size = PixelSize {
        width: 10,
        height: 10,
    };
    assert_eq!(
        ViewportTransform::new(Rect::new(0.0, 0.0, 0.0, 10.0), size),
        Err(GeometryError::InvalidExtent)
    );
    assert_eq!(
        ViewportTransform::new(Rect::new(0.0, 0.0, f32::INFINITY, 10.0), size),
        Err(GeometryError::NonFinite)
    );
    let empty = PixelSize {
        width: 0,
        height: 10,
    };
    assert_eq!(
        ViewportTransform::new(Rect::new(0.0, 0.0, 10.0, 10.0), empty),
        Err(GeometryError::InvalidExtent)
    );
}

#[test]
fn rotations_and_flip_map_the_screen_corners() {
    // Fonte 200x100 exibida girada: a área local fica 100x200.
    let t = transform(Rect::new(0.0, 0.0, 100.0, 200.0), 200, 100).with_rotation(Rotation::Cw90);
    assert_eq!(
        t.local_to_pixel(Point::new(100.0, 0.0)),
        Point::new(0.0, 0.0)
    );
    assert_eq!(
        t.local_to_pixel(Point::new(0.0, 0.0)),
        Point::new(0.0, 100.0)
    );
    let t = transform(Rect::new(0.0, 0.0, 200.0, 100.0), 200, 100).with_rotation(Rotation::Cw180);
    assert_eq!(
        t.local_to_pixel(Point::new(0.0, 0.0)),
        Point::new(200.0, 100.0)
    );
    let t = transform(Rect::new(0.0, 0.0, 100.0, 200.0), 200, 100).with_rotation(Rotation::Cw270);
    assert_eq!(
        t.local_to_pixel(Point::new(0.0, 200.0)),
        Point::new(0.0, 0.0)
    );
    let t = transform(Rect::new(0.0, 0.0, 200.0, 100.0), 200, 100).with_flip_x();
    assert_eq!(
        t.local_to_pixel(Point::new(0.0, 0.0)),
        Point::new(200.0, 0.0)
    );
}

#[test]
fn pixel_to_local_inverts_every_orientation() {
    for rotation in [
        Rotation::None,
        Rotation::Cw90,
        Rotation::Cw180,
        Rotation::Cw270,
    ] {
        for flip in [false, true] {
            let mut t =
                transform(Rect::new(10.0, 20.0, 300.0, 200.0), 600, 400).with_rotation(rotation);
            if flip {
                t = t.with_flip_x();
            }
            let back = t.local_to_pixel(t.pixel_to_local(Point::new(123.0, 45.0)));
            assert!((back.x - 123.0).abs() < 0.001 && (back.y - 45.0).abs() < 0.001);
        }
    }
}

#[test]
fn lasso_needs_three_distinct_points_and_area() {
    let t = transform(Rect::new(0.0, 0.0, 100.0, 100.0), 100, 100);
    let repeated = [
        Point::new(1.0, 1.0),
        Point::new(9.0, 9.0),
        Point::new(1.0, 1.0),
    ];
    assert_eq!(t.map_path(&repeated), Err(GeometryError::DegeneratePath));
    let line = [
        Point::new(1.0, 1.0),
        Point::new(5.0, 5.0),
        Point::new(9.0, 9.0),
    ];
    assert_eq!(t.map_path(&line), Err(GeometryError::DegeneratePath));
}

#[test]
fn lasso_keeps_local_vertices_and_clears_outside_pixels() {
    let t = transform(Rect::new(0.0, 0.0, 10.0, 10.0), 10, 10);
    let triangle = [
        Point::new(2.0, 2.0),
        Point::new(8.0, 2.0),
        Point::new(2.0, 8.0),
    ];
    let region = t.map_path(&triangle).unwrap();
    assert_eq!(bounds(&region), (2, 2, 6, 6));
    assert_eq!(
        region.polygon,
        Some(vec![
            Point::new(0.0, 0.0),
            Point::new(6.0, 0.0),
            Point::new(0.0, 6.0)
        ])
    );
    let out = region.extract(&coded_image(10, 10)).unwrap();
    assert_eq!(&out.rgba[0..4], &[2, 2, 7, 255]);
    let last = out.rgba.len() - 4;
    assert_eq!(&out.rgba[last..], &[0, 0, 0, 0]);
}

#[test]
fn extract_copies_the_region_and_validates_input() {
    let image = coded_image(8, 6);
    let region = PixelRegion {
        x: 3,
        y: 2,
        width: 2,
        height: 2,
        polygon: None,
    };
    let out = region.extract(&image).unwrap();
    assert_eq!((out.width, out.height), (2, 2));
    assert_eq!(
        out.rgba,
        [3, 2, 7, 255, 4, 2, 7, 255, 3, 3, 7, 255, 4, 3, 7, 255]
    );
    assert!(out.outputs.is_empty());

    let outside = PixelRegion {
        x: 7,
        ..region.clone()
    };
    assert_eq!(outside.extract(&image), Err(GeometryError::OutOfBounds));
    let overflow = PixelRegion {
        x: u32::MAX,
        ..region.clone()
    };
    assert_eq!(overflow.extract(&image), Err(GeometryError::OutOfBounds));
    let empty = PixelRegion {
        width: 0,
        ..region.clone()
    };
    assert_eq!(empty.extract(&image), Err(GeometryError::EmptySelection));
    let mut short = image;
    short.rgba.pop();
    assert_eq!(region.extract(&short), Err(GeometryError::BufferMismatch));
}
