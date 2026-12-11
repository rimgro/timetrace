import { StrictMode, useEffect, useState } from 'react'
import { createRoot } from 'react-dom/client'
import App from './App'
import DesignSystem from './design-system/DesignSystem'
import './index.css'

function isDesignSystemRoute(): boolean {
  return (
    window.location.hash.startsWith('#/design') ||
    new URLSearchParams(window.location.search).has('design-system')
  )
}

/** #/design-system — доска дизайн-системы; всё остальное — варианты главного экрана (App). */
function Root() {
  const [designSystem, setDesignSystem] = useState(isDesignSystemRoute)

  useEffect(() => {
    const onHashChange = () => setDesignSystem(isDesignSystemRoute())
    window.addEventListener('hashchange', onHashChange)
    return () => window.removeEventListener('hashchange', onHashChange)
  }, [])

  return designSystem ? <DesignSystem /> : <App />
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <Root />
  </StrictMode>,
)
