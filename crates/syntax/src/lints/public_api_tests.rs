use syn::visit::Visit;
use syn::{Attribute, Macro};

use crate::braces::Braces;
use crate::file::Place;
use crate::lint::lint;

lint!(PublicApiTests, "tests go through public APIs: they live in the tests directory and reach no file of src");

impl PublicApiTests<'_> {
    const TESTS: [&'static str; 3] = ["test", "rstest", "test_case"];
}

impl<'ast> Visit<'ast> for PublicApiTests<'_> {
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
