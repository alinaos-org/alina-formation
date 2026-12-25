// A bounded subset of A2UI 1.0. Catalog IDs are identifiers only. Never fetch them.
const catalog = 'https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json'
function exact(value: unknown, ...keys: string[]): value is Record<string, unknown> {
  return (
    value !== null &&
    typeof value === 'object' &&
    !Array.isArray(value) &&
    Object.keys(value).length === keys.length &&
    keys.every((k) => Object.hasOwn(value, k))
  )
}
const literal = (s: unknown): s is string => typeof s === 'string' && s.length > 0 && s.length <= 160
export function reviewSurface(messages: unknown) {
  if (!Array.isArray(messages) || messages.length !== 2) return
  const [open, patch] = messages
  if (
    !exact(open, 'version', 'createSurface') ||
    open.version !== '1.0' ||
    !exact(patch, 'version', 'updateComponents') ||
    patch.version !== '1.0'
  )
    return
  const init = open.createSurface,
    update = patch.updateComponents
  if (
    !exact(init, 'surfaceId', 'catalogId') ||
    init.catalogId !== catalog ||
    !literal(init.surfaceId) ||
    !exact(update, 'surfaceId', 'components') ||
    init.surfaceId !== update.surfaceId
  )
    return
  const nodes = update.components
  if (!Array.isArray(nodes) || nodes.length < 3 || nodes.length > 10) return
  const [root, title, ...boxes] = nodes
  if (
    !exact(root, 'component', 'id', 'children') ||
    root.component !== 'Column' ||
    root.id !== 'root' ||
    !Array.isArray(root.children) ||
    root.children.length !== nodes.length - 1 ||
    !exact(title, 'component', 'id', 'text') ||
    title.component !== 'Text' ||
    !literal(title.text)
  )
    return
  const ids = new Set(['root'])
  for (const [index, id] of root.children.entries()) {
    if (!literal(id) || ids.has(id) || nodes[index + 1]?.id !== id) return
    ids.add(id)
  }
  const choices = []
  for (const box of boxes) {
    if (
      !exact(box, 'component', 'id', 'label', 'value') ||
      box.component !== 'CheckBox' ||
      !literal(box.id) ||
      !literal(box.label) ||
      typeof box.value !== 'boolean'
    )
      return
    choices.push({ id: box.id, label: box.label, value: box.value })
  }
  return { title: title.text, choices }
}
