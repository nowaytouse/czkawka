use crate::SingleMainListModel;

pub(crate) fn get_main_list_model() -> SingleMainListModel {
    SingleMainListModel {
        checked: false,
        filled_header_row: false,
        header_row: false,
        focused_row: false,
        protected: false,
        val_int: Default::default(),
        val_str: Default::default(),
    }
}
pub(crate) fn get_model_vec(items: usize) -> Vec<SingleMainListModel> {
    (0..items).map(|_| get_main_list_model()).collect::<Vec<_>>()
}

#[cfg(any(feature = "winit_software", feature = "software"))]
pub(crate) fn headless_window() -> crate::MainWindow {
    use std::rc::Rc;

    use slint::platform::{Platform, WindowAdapter, software_renderer::MinimalSoftwareWindow};

    struct Headless;

    impl Platform for Headless {
        fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
            Ok(MinimalSoftwareWindow::new(Default::default()))
        }
    }

    slint::platform::set_platform(Box::new(Headless)).unwrap();
    crate::MainWindow::new().unwrap()
}
