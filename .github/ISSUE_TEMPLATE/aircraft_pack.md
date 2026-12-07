name: Nouveau pack aéronef (Aircraft SDK)

description: Proposer un nouveau planeur ou remorqueur conforme au validateur SI (NG-04)
labels: ["aircraft-sdk"]
body:
  - type: input
    id: aircraft_id
    attributes:
      label: Identifiant appareil (`aircraft.toml`)
      placeholder: "ls4-b"
    validations:
      required: true
  - type: input
    id: license
    attributes:
      label: Licence SPDX et URL / commit amont exact
      placeholder: "GPL-2.0-or-later · https://... @ <commit>"
    validations:
      required: true
  - type: textarea
    id: refs
    attributes:
      label: Références aérodynamiques (manuel de vol, polaire, centrage)
    validations:
      required: true
  - type: checkboxes
    id: checklist
    attributes:
      label: Vérifications SDK
      options:
        - label: "`python tools/validate_aircraft.py` passe sans erreur"
          required: true
        - label: "`python tools/audit_assets.py --check` passe avec 0 quarantaine"
          required: true
