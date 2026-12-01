// The assistant panel (ADR-017 Amendment 2; plan step C7), to the approved
// mockups: consent before the first message, an answer with the tools
// Claude used, a change it asked for waiting for the user, the states
// (strict offline, an error, a refusal, the spending warning), the
// settings, and Claude's words shown inert.
import { screen, waitFor, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'

import { expectAccessible, renderApp } from './render'

async function openBuild(user: Awaited<ReturnType<typeof renderApp>>['user']) {
  await user.click(
    screen.getByRole('button', {
      name: 'Import a Path of Building file (.xml)…',
    }),
  )
  await user.click(
    await screen.findByRole('button', { name: 'Open the dashboard' }),
  )
}

async function openPanel(
  user: Awaited<ReturnType<typeof renderApp>>['user'],
): Promise<HTMLElement> {
  await user.click(screen.getByRole('button', { name: 'Ask Claude' }))
  return screen.getByRole('complementary', { name: 'Chat with Claude' })
}

describe('assistant panel', () => {
  it('asks for consent first, then answers with the tools it used', async () => {
    const { user, api } = await renderApp()
    api.assistant['key-saved'] = true
    await openBuild(user)
    const panel = await openPanel(user)
    expect(
      within(panel).getByText(/Claude reads it through Exiled Studio/),
    ).toBeTruthy()
    await expectAccessible()

    await user.type(
      within(panel).getByRole('textbox', {
        name: 'Ask about this build (Claude sees the Dashboard)',
      }),
      'Why is my life low?{Enter}',
    )
    // Nothing is sent before the user agrees.
    const dialog = await screen.findByRole('dialog', {
      name: 'Before you ask Claude',
    })
    expect(api.assistantSent).toEqual([])
    expect(
      within(dialog).getByText(/Nothing is sent until you send a message/),
    ).toBeTruthy()
    await expectAccessible()
    await user.click(
      within(dialog).getByRole('button', { name: 'I agree, use Claude' }),
    )
    await waitFor(() =>
      expect(api.assistantSent).toEqual([
        { screen: 'Dashboard', text: 'Why is my life low?' },
      ]),
    )
    expect(await within(panel).findByText('Your life is 4,512.')).toBeTruthy()
    expect(
      within(
        within(panel).getByRole('list', { name: 'What Claude looked at' }),
      ).getByText(/Read the build/),
    ).toBeTruthy()
    expect(
      within(panel).getByText(
        'This answer ≈ $0.04 · this chat ≈ $0.04 (estimates)',
      ),
    ).toBeTruthy()
    await expectAccessible()

    // A new chat forgets it.
    await user.click(within(panel).getByRole('button', { name: 'New chat' }))
    await waitFor(() =>
      expect(within(panel).queryByText('Your life is 4,512.')).toBeNull(),
    )
  })

  it('shows a change Claude asked for, waiting for the user', async () => {
    const { user, api } = await renderApp()
    api.assistant.consented = true
    api.assistant['key-saved'] = true
    await openBuild(user)
    const panel = await openPanel(user)
    api.addBuildRequest(
      {
        'set-config-input': {
          name: 'conditionFullLife',
          value: { boolean: true },
        },
      },
      'assistant',
    )
    // An outside client's request is the AI connection page's, not the
    // panel's.
    api.addBuildRequest(
      { 'remove-config-input': { name: 'conditionLowLife' } },
      'mcp',
    )
    await user.type(within(panel).getByRole('textbox'), 'Full life?{Enter}')
    const requests = await within(panel).findByRole('region', {
      name: 'Changes Claude asked for',
    })
    const cards = within(requests).getAllByRole('article')
    expect(cards).toHaveLength(1)
    expect(
      within(cards[0] as HTMLElement).getByText('conditionFullLife = enabled'),
    ).toBeTruthy()
    await user.click(
      within(cards[0] as HTMLElement).getByRole('button', { name: /Approve/ }),
    )
    await waitFor(() =>
      expect(
        within(panel).queryByRole('region', {
          name: 'Changes Claude asked for',
        }),
      ).toBeNull(),
    )
  })

  it('shows Claude’s words as text: no HTML, image, or link', async () => {
    const { user, api } = await renderApp()
    api.assistant.consented = true
    api.assistant['key-saved'] = true
    api.assistantScript = [
      {
        text: {
          text: '**Bold** answer.\n\n- one\n- two\n\n<img src=x onerror="alert(1)"><script>alert(2)</script> ![p](https://example.com/p.png) [click](javascript:alert(3)) <a href="https://evil.example">x</a>',
        },
      },
      { done: { outcome: 'answered', tools: 0 } },
    ]
    await openBuild(user)
    const panel = await openPanel(user)
    await user.type(within(panel).getByRole('textbox'), 'Q{Enter}')
    const bold = await within(panel).findByText('Bold')
    expect(bold.tagName).toBe('STRONG')
    expect(within(panel).getByText('one').tagName).toBe('LI')
    expect(panel.querySelector('img')).toBeNull()
    expect(panel.querySelector('script')).toBeNull()
    expect(panel.querySelector('a')).toBeNull()
    expect(panel.querySelector('[onerror]')).toBeNull()
    expect(within(panel).getByText(/javascript:alert\(3\)/)).toBeTruthy()
    expect(within(panel).getByText(/<img src=x/)).toBeTruthy()
  })

  it('says why it cannot answer: offline, an error, a refusal', async () => {
    const { user, api } = await renderApp()
    api.assistant.consented = true
    api.assistant['key-saved'] = true
    await openBuild(user)
    const panel = await openPanel(user)

    api.assistantScript = [
      {
        failed: {
          error: { code: 'CLAUDE_OVERLOADED', message: 'overloaded' },
        },
      },
    ]
    await user.type(within(panel).getByRole('textbox'), 'Q{Enter}')
    const alert = await within(panel).findByRole('alert')
    expect(within(alert).getByText('Claude could not be reached')).toBeTruthy()
    expect(within(alert).getByText(/Anthropic is busy right now/)).toBeTruthy()

    api.assistantScript = [{ done: { outcome: 'refused', tools: 0 } }]
    await user.type(within(panel).getByRole('textbox'), 'Something{Enter}')
    expect(
      await within(panel).findByText('Claude declined this request'),
    ).toBeTruthy()
    // The refused message was taken back.
    expect(within(panel).queryByText('Something')).toBeNull()

    // Strict offline: off, and why.
    api.updates.mode = 'strict-offline'
    api.assistant.offline = true
    await user.click(
      within(panel).getByRole('button', { name: 'Close the panel' }),
    )
    await user.click(screen.getByRole('button', { name: 'About' }))
    await user.click(screen.getByRole('button', { name: 'Ask Claude' }))
    const off = screen.getByRole('complementary', { name: 'Chat with Claude' })
    await waitFor(() =>
      expect(
        within(off).getByText('Exiled Studio is set never to connect'),
      ).toBeTruthy(),
    )
    expect(within(off).queryByRole('textbox')).toBeNull()
  })

  it('warns once a chat costs more than the amount set', async () => {
    const { user, api } = await renderApp()
    api.assistant.consented = true
    api.assistant['key-saved'] = true
    api.assistant['spend-warning'] = 2
    api.assistantScript = [
      { text: { text: 'Done.' } },
      { cost: { message: 0.06, chat: 2.1, partial: false } },
      { done: { outcome: 'answered', tools: 0 } },
    ]
    await openBuild(user)
    const panel = await openPanel(user)
    await user.type(within(panel).getByRole('textbox'), 'Q{Enter}')
    const warning = await within(panel).findByText(
      'This chat has cost about $2.10',
    )
    expect(warning).toBeTruthy()
    expect(
      within(panel).getByText(/That is over the \$2.00 you set/),
    ).toBeTruthy()
    await user.click(within(panel).getByRole('button', { name: 'Keep going' }))
    expect(
      within(panel).queryByText('This chat has cost about $2.10'),
    ).toBeNull()
  })

  it('keeps its settings on the AI connection page', async () => {
    const { user, api } = await renderApp()
    await openBuild(user)
    await user.click(screen.getByRole('button', { name: 'AI connection' }))
    const settings = await screen.findByRole('region', { name: 'AI assistant' })
    await user.type(
      within(settings).getByLabelText('Anthropic API key'),
      'sk-ant-api03-abcdefghijkl-4f2a',
    )
    await user.click(within(settings).getByRole('button', { name: 'Save key' }))
    expect(await within(settings).findByText('sk-ant-…4f2a')).toBeTruthy()
    expect(within(settings).queryByDisplayValue(/sk-ant-api03/)).toBeNull()
    await user.selectOptions(
      within(settings).getByRole('combobox', { name: 'Model' }),
      'claude-haiku-5-5',
    )
    await waitFor(() => expect(api.assistant.model).toBe('claude-haiku-5-5'))
    expect(
      (
        within(settings).getByRole('radio', {
          name: /Claude Code on this computer/,
        }) as HTMLInputElement
      ).disabled,
    ).toBe(true)
    // Turning it on shows what is sent first.
    await user.click(
      within(settings).getByRole('button', {
        name: 'Agree and turn Claude on',
      }),
    )
    const dialog = await screen.findByRole('dialog', {
      name: 'Before you ask Claude',
    })
    await user.click(
      within(dialog).getByRole('button', { name: 'I agree, use Claude' }),
    )
    await waitFor(() => expect(api.assistant.consented).toBe(true))
    expect(
      await within(settings).findByRole('button', {
        name: 'Turn off and forget my agreement',
      }),
    ).toBeTruthy()
    await expectAccessible()
  })
})
