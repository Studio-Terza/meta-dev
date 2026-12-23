struct Node;

struct Given;

trait First {
    fn first(&self) -> usize;
}

trait Second {
    fn second(&self) -> usize;
}

impl Node {
    fn counted(&self) -> usize {
        1
    }

    fn sized(&self) -> usize {
        2
    }

    fn found(&self) -> Option<usize> {
        None
    }

    fn sought(&self) -> Option<usize> {
        None
    }

    fn listed(&self) -> Vec<String> {
        Vec::new()
    }

    fn named(&self) -> Vec<String> {
        Vec::new()
    }

    fn said(&self) -> &str {
        "said"
    }

    fn told(&self) -> &str {
        "told"
    }

    fn taken(&self, taken: usize) -> Given {
        Given
    }

    fn given(&self, given: usize) -> Given {
        Given
    }
}

impl First for Node {
    fn first(&self) -> usize {
        3
    }
}

impl Second for Node {
    fn second(&self) -> usize {
        4
    }
}
