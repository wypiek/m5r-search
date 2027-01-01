import type { HTMLAttributes } from 'react'
import { AnalogLightingProvider } from '../analog-ui/registry/hooks/use-analog-lighting'
import { cn } from '../cn'

/** Put every dial, switch, meter and display inside one of these. It brings their finish, and the light that follows the pointer. */
export const Hardware = ({ className, children, ...rest }: HTMLAttributes<HTMLDivElement>) => (
  <div className={cn('analog', className)} {...rest}>
    <AnalogLightingProvider interactiveLighting>{children}</AnalogLightingProvider>
  </div>
)
