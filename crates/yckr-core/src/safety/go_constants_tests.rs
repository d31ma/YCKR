use crate::safety::QueryCheck;
use std::path::Path;

fn refusals(source: &str) -> usize {
    let path = Path::new("server/stores/ArticleStore.go");
    QueryCheck::diagnostics([(path, source.as_bytes())].into_iter()).len()
}

#[test]
fn a_go_constant_is_safe_query_text() {
    for source in [
        "func (s *Store) Find(name string) {\n\tconst query = \"SELECT id FROM articles WHERE name = $1\"\n\ts.db.Query(query, name)\n}\n",
        "func (s *Store) Find(name string) {\n\tconst query = `\n\t\tSELECT id\n\t\tFROM articles\n\t`\n\ts.db.Query(query, name)\n}\n",
        "const findArticle string = \"SELECT 1\"\n\nfunc (s *Store) Find() {\n\ts.db.QueryRow(findArticle)\n}\n",
        "const (\n\tfirst = \"SELECT 1\"\n\tsecond = \"SELECT 2\"\n)\n\nfunc (s *Store) Find() {\n\ts.db.Query(second)\n}\n",
    ] {
        assert_eq!(refusals(source), 0, "{source}");
    }
}

#[test]
fn a_go_variable_is_never_safe_query_text() {
    for source in [
        "func (s *Store) Find(name string) {\n\tquery := \"SELECT \" + name\n\ts.db.Query(query)\n}\n",
        "func (s *Store) Find(name string) {\n\tvar query = \"SELECT \" + name\n\ts.db.Query(query)\n}\n",
        "func (s *Store) Find(query string) {\n\ts.db.Query(query)\n}\n",
        "const query = \"SELECT 1\"\n\nfunc (s *Store) Find(query string) {\n\ts.db.Query(query)\n}\n",
        "const query = \"SELECT 1\"\n\nfunc (s *Store) Find(\n\tquery string,\n) {\n\ts.db.Query(query)\n}\n",
        "const query = \"SELECT 1\"\n\nfunc (s *Store) Find(name string) {\n\tother, query := 1, name\n\ts.db.Query(query)\n}\n",
        "const query = \"SELECT 1\"\n\nfunc (s *Store) Find(name string) {\n\ts.db.Query(query + name)\n}\n",
        "const (\n\tquery = \"SELECT 1\"\n)\n\nvar (\n\tother = 1\n\ttext = \"\"\n)\n\nfunc (s *Store) Find() {\n\ts.db.Query(text)\n}\n",
    ] {
        assert_eq!(refusals(source), 1, "{source}");
    }
}

#[test]
fn a_name_in_a_var_group_hides_the_constant() {
    let source = "const query = \"SELECT 1\"\n\nfunc (s *Store) Find(name string) {\n\tvar (\n\t\tquery = \"SELECT \" + name\n\t)\n\ts.db.Query(query)\n}\n";
    assert_eq!(refusals(source), 1);
}
