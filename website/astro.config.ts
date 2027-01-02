import starlight from '@astrojs/starlight'
import { defineConfig } from 'astro/config'
import starlightLinksValidator from 'starlight-links-validator'

const repo = 'https://github.com/vanam-san/cuneva'

export default defineConfig({
  site: 'https://vanam-san.github.io',
  base: '/cuneva',
  // The screenshots are shared with the README and live in ../docs/screenshots.
  vite: { server: { fs: { allow: ['..'] } } },
  integrations: [
    starlight({
      title: 'Cuneva',
      description: 'A private expense tracker and budget for Android, Windows and Linux.',
      logo: { src: './public/favicon.svg' },
      favicon: '/favicon.svg',
      social: [{ icon: 'github', label: 'GitHub', href: repo }],
      editLink: { baseUrl: `${repo}/edit/master/website/` },
      customCss: ['./src/styles/custom.css'],
      components: { Head: './src/components/Head.astro' },
      // A broken internal link fails the build. The development guide links to localhost on purpose.
      plugins: [starlightLinksValidator({ errorOnLocalLinks: false })],
      sidebar: [
        { label: 'Start here', items: ['guide/features', 'guide/install', 'guide/first-start'] },
        {
          label: 'Using Cuneva',
          items: [
            'guide/accounts',
            'guide/transactions',
            'guide/budget',
            'guide/schedules',
            'guide/rules',
            'guide/import-export',
            'guide/dashboards',
            'guide/currencies',
          ],
        },
        { label: 'Keeping it safe', items: ['guide/backups', 'guide/passwords', 'privacy'] },
        { label: 'Help', items: ['guide/faq', 'changelog'] },
        {
          label: 'For developers',
          collapsed: true,
          items: ['developers/development', 'developers/architecture', 'developers/tech-stack'],
        },
      ],
    }),
  ],
})
