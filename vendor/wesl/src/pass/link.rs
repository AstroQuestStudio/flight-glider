use wgsl_parse::{SyntaxNode, syntax::TranslationUnit};

use crate::pass::{self, Module, UsedItems};

/// Merge all declarations into a single module.
///
/// If `used_items` is set, the final module includes only used items. Otherwise, it
/// includes all declarations.
pub fn link(modules: &[Module], used_items: Option<&UsedItems>) -> TranslationUnit {
    let mut result = TranslationUnit::default();
    // Veystralis M-39 : ordre de liaison déterministe. `modules` arrive dans l'ordre de parcours d'une
    // HashMap à graine aléatoire (`UsedItems`, voir `pass::compile`) : le WGSL final changeait d'ordre
    // de déclarations à chaque lancement, donc le SPIR-V aussi, et le cache de pipelines du pilote ne
    // servait jamais (il grossissait). Le module principal reste en tête, les autres sont triés par
    // chemin ; l'ordre des déclarations de portée module n'a pas de sens en WGSL.
    let mut ordered: Vec<(usize, String, &Module)> = modules
        .iter()
        .enumerate()
        .map(|(i, m)| (i, m.path.to_string(), m))
        .collect();
    ordered.sort_by(|a, b| (a.0 != 0, &a.1).cmp(&(b.0 != 0, &b.1)));
    for module in ordered.into_iter().map(|(_, _, m)| m) {
        if let Some(used_items) = &used_items {
            result.global_declarations.extend(
                module
                    .syntax
                    .global_declarations
                    .iter()
                    .filter(|decl| {
                        decl.is_const_assert()
                            || decl
                                .ident()
                                .is_some_and(|id| used_items.get_ident(&module.path, &id).is_some())
                    })
                    .cloned(),
            );
        } else {
            result
                .global_declarations
                .extend(module.syntax.global_declarations.clone());
        }
        result
            .global_directives
            .extend(module.syntax.global_directives.clone());
    }

    pass::strip_visibility(&mut result);

    // TODO: <https://github.com/webgpu-tools/wesl-spec/issues/71>
    // currently the behavior is:
    // * include all directives used (if strip)
    // * include all directives (if not strip)
    result.global_directives.dedup();

    result
}
