use crate::types::{Shape, ShapeValue};

pub fn resolve_shape_value(shape: ShapeValue) -> f32 {
    match shape {
        ShapeValue::Shape(Shape::Circle) => 9999.0,
        ShapeValue::Shape(Shape::Rounded) => 8.0,
        ShapeValue::Shape(Shape::Square) => 0.0,
        ShapeValue::Radius(radius) => radius,
    }
}
