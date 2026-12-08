// 幕二 · 反转：两秒黑屏，一句问句。
import React from 'react'
import { AbsoluteFill } from 'remotion'
import { theme } from '../theme'
import { TypeBlock } from '../components/TypeBlock'
import { Grain } from '../components/Film'
import { Sfx } from '../components/Gadgets'

export const Question: React.FC = () => {
  return (
    <AbsoluteFill style={{ background: '#000000', alignItems: 'center', justifyContent: 'center' }}>
      <div style={{ width: 1500 }}>
        <TypeBlock
          lines={[{ text: '如果反过来呢？', size: 116, color: theme.colors.white }]}
          start={4}
          cpf={0.5}
          align="center"
          cursorColor={theme.colors.white}
        />
      </div>
      <Grain dark opacity={0.05} />
      <Sfx name="beep" at={2} vol={0.3} />
    </AbsoluteFill>
  )
}
