name: Signaler un bug

description: Signaler un comportement anormal, un crash ou une approximation physique
labels: ["bug"]
body:
  - type: input
    id: platform
    attributes:
      label: Système et GPU
      placeholder: "Windows 11 / Ubuntu 24.04 · Intel Iris Xe / RTX 4060"
    validations:
      required: true
  - type: input
    id: glider
    attributes:
      label: Appareil et scénario
      placeholder: "ASK 21 · Corbas LFYJ · remorqué"
    validations:
      required: true
  - type: textarea
    id: repro
    attributes:
      label: Étapes de reproduction
      description: Commande exacte (`cargo run ...`) ou manipulations effectuées
    validations:
      required: true
  - type: textarea
    id: observed
    attributes:
      label: Résultat observé vs attendu
    validations:
      required: true
