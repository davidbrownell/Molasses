use i_slint_backend_testing::ElementHandle;
use molasses_ui::HelloWindow;

#[test]
fn displays_hello_world() {
    i_slint_backend_testing::init_no_event_loop();
    let window = HelloWindow::new().unwrap();

    let greetings: Vec<_> =
        ElementHandle::find_by_element_id(&window, "HelloWindow::greeting").collect();

    assert_eq!(greetings.len(), 1);
    assert_eq!(
        greetings[0].accessible_label().as_deref(),
        Some("Hello, world")
    );
}
