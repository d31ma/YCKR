use crate::model::ModelField;
use crate::number_limit::NumberLimit;

#[derive(Clone, Debug)]
pub struct CheckPlace {
    pub path: String,
    pub depth: usize,
    pub limit: Option<NumberLimit>,
}

impl CheckPlace {
    pub fn root(path: &str, limit: Option<NumberLimit>) -> Self {
        Self {
            path: path.to_owned(),
            depth: 0,
            limit,
        }
    }

    pub fn deeper(&self) -> Self {
        self.at(self.path.clone(), self.limit)
    }

    pub fn item(&self, index: usize) -> Self {
        self.at(format!("{}[{index}]", self.path), self.limit)
    }

    pub fn field(&self, field: &ModelField) -> Self {
        let path = format!("{}.{}", self.path, field.name);
        self.at(path.trim_start_matches('.').to_owned(), field.limit)
    }

    pub fn alias(&self, limit: Option<NumberLimit>) -> Self {
        self.at(self.path.clone(), limit)
    }

    fn at(&self, path: String, limit: Option<NumberLimit>) -> Self {
        Self {
            path,
            depth: self.depth + 1,
            limit,
        }
    }
}
