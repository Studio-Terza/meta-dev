use syn::visit::Visit;
use syn::{Attribute, Macro};

use crate::braces::Braces;
use crate::file::Place;
use crate::lints::{Lint, Search};

#[derive(Debug)]
pub(crate) struct PublicApiTests;

impl Lint for PublicApiTests {
    const HEADLINE: &'static str =
        "tests go through public APIs: they live in the tests directory and reach no file of src";
}

impl PublicApiTests {
    const TESTS: [&'static str; 3] = ["test", "rstest", "test_case"];
}

impl<'ast> Visit<'ast> for Search<'_, PublicApiTests> {
    fn visit_attribute(&mut self, attribute: &'ast Attribute) {
        let marked = attribute.path().segments.last().filter(|_| self.file.place() == Place::Shipped);
        let test = marked.filter(|last| PublicApiTests::TESTS.iter().any(|name| last.ident == name));
        self.note(test, "a test in src");
        self.note(attribute.path().is_ident("path").then_some(attribute), "a module at a #[path]");
    }

    fn visit_macro(&mut self, invocation: &'ast Macro) {
        Braces::walk(invocation, self);
    }
}
