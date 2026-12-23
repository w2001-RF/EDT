# apps/mobile

Application des enseignants (phase 5), Expo SDK 58 / React Native, MVVM avec
MobX. Les ViewModels (`TeacherViewModel`, `ProposalViewModel`,
`AbsenceRequestViewModel`, `ProfileViewModel`) sont dans
`packages/viewmodels/src/teacher.ts` et testés sans émulateur ; ce dossier ne
contient que les Vues (`src/screens`) et la colle (`src/store.ts` : réglages
gardés sur le téléphone, onglets, vérification des nouvelles propositions).

Écrans : « Ma journée », « Remplacement proposé », « Semaine », « Absence »,
« Profil ». Textes en français et en arabe dans `packages/core/src/i18n.ts`
(section `mobile`).

```sh
pnpm --filter @edt/mobile start        # Expo Go
pnpm --filter @edt/mobile web          # aperçu navigateur
pnpm --filter @edt/mobile typecheck
```

Voir le README racine (« Application mobile ») pour la connexion au serveur
et les limites (pas de connexion, notifications seulement appli ouverte).
