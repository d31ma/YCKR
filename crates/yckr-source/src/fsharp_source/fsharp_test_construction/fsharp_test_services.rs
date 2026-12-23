pub(super) struct FsharpTestServices<'a> {
    owners: &'a [(String, Vec<(String, String)>)],
    plain: &'a [String],
    fakes: &'a [(String, String)],
    open: Vec<String>,
    order: Vec<String>,
}

impl<'a> FsharpTestServices<'a> {
    pub(super) fn new(
        owners: &'a [(String, Vec<(String, String)>)],
        plain: &'a [String],
        fakes: &'a [(String, String)],
    ) -> Self {
        Self {
            owners,
            plain,
            fakes,
            open: Vec::new(),
            order: Vec::new(),
        }
    }

    pub(super) fn order(mut self, owner: &str) -> Result<Vec<String>, String> {
        self.visit(owner)?;
        Ok(self.order)
    }

    pub(super) fn needs(&self, owner: &str) -> &'a [(String, String)] {
        self.owners
            .iter()
            .find(|(name, _)| name == owner)
            .map(|(_, needs)| needs.as_slice())
            .unwrap_or_default()
    }

    fn visit(&mut self, owner: &str) -> Result<(), String> {
        self.open.push(owner.to_owned());
        self.needs(owner)
            .iter()
            .filter(|(field, provider)| self.builds(field, provider))
            .map(|(_, provider)| provider.clone())
            .collect::<Vec<_>>()
            .into_iter()
            .try_for_each(|provider| self.add(provider))?;
        self.open.pop();
        Ok(())
    }

    fn builds(&self, field: &str, provider: &str) -> bool {
        let known = [
            self.plain.iter().any(|name| name == provider),
            self.owners.iter().any(|(name, _)| name == provider),
        ];
        let faked = self.fakes.iter().any(|(name, _)| name == field);
        [known.contains(&true), faked] == [true, false]
    }

    fn add(&mut self, provider: String) -> Result<(), String> {
        self.refuse_circle(&provider)?;
        if self.order.contains(&provider) {
            return Ok(());
        }
        self.visit(&provider)?;
        self.order.push(provider);
        Ok(())
    }

    fn refuse_circle(&self, provider: &str) -> Result<(), String> {
        self.open
            .iter()
            .position(|name| name == provider)
            .map_or(Ok(()), |start| Err(self.circle(start)))
    }

    fn circle(&self, start: usize) -> String {
        let names = &self.open[start..];
        let needs = names
            .iter()
            .zip(names.iter().cycle().skip(1))
            .map(|(name, needed)| format!("{name} needs {needed}"))
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "Test.construct cannot build {}: {needs}. Declare one as a Fake.",
            self.open[0]
        )
    }
}
