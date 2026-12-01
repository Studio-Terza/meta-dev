use crate::shapes::Shapes;

#[test]
fn shapes_start_empty() -> Result<(), Box<dyn std::error::Error>> {
    let shapes = Shapes { held: Vec::new() };
    assert!(shapes.held.is_empty());
    Ok(())
}
