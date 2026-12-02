# École Plus – Spécification des écrans EDT

Dec 2, 2026 · @wassim rifay

## Objet et périmètre

Ce document décrit les six écrans de la maquette « EDT École » telle qu'elle est aujourd'hui, adaptée à la charte d'École Plus (Kenitra) : trois écrans web (React), un écran desktop (Rust, Slint) et deux écrans mobiles (React Native). Il sert de référence pour le développement de l'interface et pour valider les écrans avec la direction de l'école.

La maquette illustre les trois étages du moteur : **semaine type** optimisée, **calendrier annuel** déplié, **réparation** du planning lors des absences. Les noms d'enseignants et les chiffres sont des exemples.

## Charte graphique École Plus

Reprise des supports de communication de l'école (affiches de rentrée, Summer Camp, Test d'excellence, fêtes nationales).

| Élément | Valeur | Usage dans l'application |
| --- | --- | --- |
| Bleu marine principal | `#0B2185` | Boutons principaux, titres, sélection |
| Bleu marine foncé | `#0A1A66` | Fond du menu latéral |
| Bleu marine actif | `#1C3199` | Élément de menu actif |
| Rouge École Plus | `#DA0517` | Jours fériés, alertes, dates de rentrée, langue active |
| Fond clair | `#F5F6FA` | Fond des pages |
| Bleu pâle | `#D3DAF4` | Jours de cours dans le calendrier |

- **Logo** : « E+ » (E bleu marine, croix rouge) avec « ÉCOLE PLUS ». Dans le menu bleu, il est posé sur une tuile blanche pour rester lisible.
- **Typographie** : titres en Montserrat très gras (800), proche des affiches ; texte courant en Inter.
- **Slogan** : « Votre réussite est notre priorité », en italique sous le menu.
- **Langues** : français et arabe ; le bouton de langue active est rouge.
- **Accessibilité** : vrais boutons et liens, cibles tactiles d'au moins 44 px, contraste du texte d'au moins 4,5:1.

## Navigation web

Menu latéral bleu marine, commun aux pages web, qui passe au-dessus du contenu sur écran étroit :

- Tableau de bord
- Semaine type
- Calendrier annuel
- Absences et remplacements
- Enseignants
- Salles et terrains
- Classes et effectifs
- Contraintes
- Versions

En bas du menu : le slogan, puis le choix de langue **FR / العربية**.

## Écran Semaine type

**But** : construire et ajuster l'emploi du temps hebdomadaire d'une classe pour une période.

- **En-tête** : période (« Période 1 : 7 sept. – 17 oct. 2026 »), classe et effectif (« 1re année collège · Classe A · 32 élèves »), boutons *Exporter* et *Lancer la résolution* (le libellé devient « Résolution en cours… » pendant le calcul).
- **Sélecteur de classe** : pastilles 1AC-A, 1AC-B, 2AC-A, 2AC-B, 3AC-A.
- **Indicateurs** : contraintes dures (0 violation), pénalités souples (trous, préférences), moteur et durée (CP-SAT · 38 s), version (v12 · brouillon).
- **Grille** : lundi → samedi, créneaux 08:00–12:00 et 14:00–18:00 ; mercredi et samedi après-midi libres. Chaque séance montre matière, enseignant et salle, avec une couleur par matière. Cliquer sélectionne la séance ; une séance épinglée a un contour en pointillés.
- **Panneau « Séance sélectionnée »** : matière, jour et horaire, enseignant, salle, contrôle de capacité (« 36 ≥ 32 élèves »), boutons *Épingler / Désépingler* et *Déplacer…*.
- **Panneau « Assistant IA »** : explication d'une infaisabilité en clair (labo de physique insuffisant pour 2AC), champ de saisie d'une contrainte en langage naturel, aperçu de la contrainte structurée (`TeacherUnavailable { Benani, MER, après-midi, dure }`), boutons *Confirmer* / *Rejeter*.

## Écran Calendrier annuel

**But** : voir l'année scolaire 2026-2027 jour par jour et mesurer les heures réellement dispensées.

- **Sources** affichées : décision ministérielle 047.26 et calendrier interne École Plus. Boutons *Ajouter un jour exceptionnel* et *Déplier la semaine type*.
- **Frise** : une ligne par mois (septembre 2026 → juin 2027), une case par jour. Types : cours, rentrée échelonnée, vacances, jour férié, férié provisoire (contour pointillé rouge), grille Ramadan, dimanche. Une info-bulle donne la date et le type.
- **Volume annuel** (exemple 1AC-A) : cible, planifié, écart et cause par matière (lundis fériés, Aïd Al-Fitr provisoire, grille Ramadan raccourcie), avec *Proposer une rotation* et *Planifier un rattrapage*.
- **Rentrée École Plus** :

| Date | Qui |
| --- | --- |
| Jeudi 27 août | Personnel administratif et éducatif |
| Jeudi 3 septembre | Maternelle et primaire |
| Vendredi 4 septembre | Collège (1re, 2e et 3e année) |
| Lundi 7 septembre | Début des cours, cérémonie d'ouverture |

- **Fêtes à confirmer** : Aïd Al-Fitr (\~10–11 mars 2027), Aïd Al-Adha (\~17–18 mai 2027), 1er Moharram (\~6 juin 2027), stockées à ±1 jour ; la semaine concernée est replanifiée à la confirmation.

## Écran Absences et remplacements

**But** : couvrir les séances d'un enseignant absent, au plus juste.

- **Liste des absences** (cartes cliquables) avec statut coloré : *À couvrir* (rouge), *Période créée*, *Couverte*. Exemples : M. Tazi, événement familial, 2 jours ; Mme Chraibi, congé de maternité, 14 semaines ; M. Alami, formation, 1 jour. Mention : le motif n'est jamais transmis à l'assistant IA.
- **Absence courte** : nombre de séances à couvrir, pastilles par séance, puis les trois meilleures options calculées (remplaçant qualifié et libre avec sa charge hebdomadaire, ou étude surveillée), chacune avec un bouton *Affecter* qui passe à *Affecté*. Recommandation de l'assistant IA en dessous.
- **Absence longue** : création d'une nouvelle période avec un vacataire, re-résolution avec tout le reste épinglé. Résumé (séances déplacées, enseignant changé, séances inchangées), extrait du diff (lignes retirées en rouge, ajoutées en vert), boutons *Valider la version v13* et *Voir tout le diff*.

## Application desktop (Rust, Slint)

Fenêtre native « École Plus — Emplois du temps 2026-2027 » avec le logo dans la barre de titre.

- **Barre d'outils** : *Importer Excel*, *Exporter PDF*, *Résoudre localement* ; bascule **Autonome / Connecté au serveur**.
- **Colonne gauche** : enseignants, classes (avec effectifs) et salles.
- **Centre** : semaine type de l'enseignant sélectionné (exemple : M. Alami, 22 h / 44 h, 2 trous), une case par classe et salle.
- **Colonne droite** : dernière résolution (violations, durée, version locale) et explication de la synchronisation en mode autonome.
- **Barre d'état** : base locale `edt.sqlite`, solveur CP-SAT embarqué, état hors ligne, « École Plus · Kenitra · FR · العربية ».

## Application mobile (React Native, MVVM)

**Ma journée** (enseignant) :

- Logo, salutation et date du jour, nombre de séances.
- Carte bleu marine *Remplacement proposé* (matière, classe, horaire, salle, enseignant remplacé) qui ouvre l'écran suivant.
- Liste chronologique des séances du jour, puis charge de la semaine (26 h / 44 h).
- Barre d'onglets : *Aujourd'hui*, *Semaine*, *Absence*, *Profil*.

**Remplacement proposé** :

- Retour vers *Ma journée*, séance concernée, raisons du choix (qualification, disponibilité, charge la plus basse), consignes laissées par l'enseignant absent.
- Boutons *Accepter le remplacement* et *Je ne peux pas*. Après réponse : confirmation verte, ou message indiquant que l'option suivante est proposée à un autre enseignant.

Côté code, chaque écran a son ViewModel (état + commandes) partagé avec le web ; seules les Vues diffèrent.

## Parcours clés

**Ajouter une contrainte avec l'assistant**

1. Le responsable écrit la contrainte en français dans *Semaine type*.
2. L'assistant affiche la contrainte structurée.
3. Le responsable confirme ; la contrainte est enregistrée avec son texte d'origine.
4. Il relance la résolution et consulte les indicateurs.

**Couvrir une absence courte**

1. Une absence est déclarée ; elle apparaît *À couvrir* dans *Absences et remplacements*.
2. Pour chaque séance, le responsable choisit parmi les trois options et clique *Affecter*.
3. Le remplaçant reçoit la proposition sur mobile et l'accepte ou la refuse.
4. En cas de refus, l'option suivante est proposée automatiquement.

**Gérer un congé long**

1. Le congé est saisi avec ses dates ; une nouvelle période est créée avec un vacataire.
2. Le moteur re-résout en épinglant tout le reste.
3. Le responsable relit le diff puis valide la nouvelle version.

**Confirmer une fête religieuse**

1. La date lunaire est stockée comme provisoire dans le calendrier.
2. À l'annonce officielle, elle est confirmée.
3. La semaine concernée est replanifiée et les écarts de volume sont mis à jour.

## Données d'exemple et points à compléter

- Noms d'enseignants, effectifs, volumes horaires, durées de résolution et charges : **exemples** à remplacer par les données réelles d'École Plus.
- Cycles montrés : maternelle, primaire, collège. Le lycée n'apparaît pas dans les supports de l'école : à confirmer.
- Horaires de l'administration (lundi–vendredi 8h30–17h30, samedi 9h00–13h00) : à intégrer si l'application doit les afficher.
- Logo : extrait d'une affiche compressée ; remplacer par le fichier original (PNG ou SVG).
- Interface arabe : seul le sélecteur de langue est dessiné ; les écrans en arabe (sens de lecture de droite à gauche) restent à concevoir.
- Écrans non dessinés : Tableau de bord, Enseignants, Salles et terrains, Classes et effectifs, Contraintes, Versions.
