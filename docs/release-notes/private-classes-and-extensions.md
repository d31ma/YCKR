# A method in a private class or a private extension counts as private

YC1314 refuses a decision or a loop in a public method, and a second one in a private method. The check now also reads
the access of the class or the extension around the method:

- **Swift:** a method in a `private extension` or a `fileprivate extension` is private. A method that says `public`,
  `internal`, `package` or `open` itself keeps that access.
- **Kotlin:** a method in a `private class` or a `private object` is private, also when the method says `public`.

```swift
private extension ItemService {
    func pick(_ items: [Item]) -> Item? {
        if items.isEmpty { return nil }
        return items[0]
    }
}
```

Such a method may hold one decision. The other languages that write `private` before a class follow the same rule.

The check for a public member that nothing uses reads the same access, so it no longer reports these methods.
