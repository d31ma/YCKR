class ThemeAuto {
  /** @type {string} */
  static _KEY = 'w-theme'
  /** @type {string} */
  static _THEME = 'auto'

  /** @returns {string | null} */
  static saved() {
    try {
      return localStorage.getItem(ThemeAuto._KEY)
    } catch {
      return null
    }
  }

  /** @returns {void} */
  static save() {
    if (ThemeAuto.saved() !== null) return
    try {
      localStorage.setItem(ThemeAuto._KEY, ThemeAuto._THEME)
    } catch {
      return
    }
  }

  /** @returns {void} */
  static show() {
    const theme = ThemeAuto.saved() ?? ThemeAuto._THEME
    document.documentElement.setAttribute(ThemeAuto._KEY, theme)
  }
}

ThemeAuto.save()
ThemeAuto.show()
