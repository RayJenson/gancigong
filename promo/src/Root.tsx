import React from 'react'
import { Composition } from 'remotion'
import { Promo, TOTAL } from './Promo'
import { STAGE } from './theme'
import './fonts'

export const Root: React.FC = () => (
  <>
    <Composition
      id="Promo"
      component={Promo}
      durationInFrames={TOTAL}
      fps={STAGE.fps}
      width={STAGE.width}
      height={STAGE.height}
    />
  </>
)
