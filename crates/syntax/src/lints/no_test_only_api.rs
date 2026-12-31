use syn::visit::Visit;
use syn::{Attribute, Macro, Meta, Path};

use crate::braces::Braces;
use crate::file::Place;
use crate::lint::lint;
use crate::words::Words;

lint!(NoTestOnlyApi, "shipped code has no test-only API: no build knows of tests, and nothing public is hidden");

impl NoTestOnlyApi<'_> {
    const CONDITIONS: [&'static str; 2] = ["cfg", "cfg_attr"];

    fn conditional(&mut self, path: &Path, tokens: &impl ToString) {
        let condition = NoTestOnlyApi::CONDITIONS.iter().any(|name| path.is_ident(name));
        let tested = Some(path).filter(|_| condition && Words::among(tokens, &Words::TESTING).is_some());
        self.note(tested, "a condition on tests; test through the API every build has");
    }
}

impl<'ast> Visit<'ast> for NoTestOnlyApi<'_> {
    fn visit_attribute(&mut self, attribute: &'ast Attribute) {
        let Meta::List(list) = &attribute.meta else { return };
        self.conditional(&list.path, &list.tokens);
        let hidden = list.path.is_ident("doc") && list.tokens.to_string() == "hidden";
        let shipped = self.file.place() == Place::Shipped;
        self.note((hidden && shipped).then_some(attribute), "#[doc(hidden)]; document it, or make it private");
    }

    fn visit_macro(&mut self, invocation: &'ast Macro) {
        self.conditional(&invocation.path, &invocation.tokens);
        Braces::walk(invocation, self);
    }
}
