import * as React from "react"
import {
  Atom,
  BookOpen,
  Brain,
  Briefcase,
  Code,
  Dna,
  Drama,
  FlaskConical,
  Globe,
  GraduationCap,
  HeartPulse,
  House,
  Landmark,
  Languages,
  Music,
  Palette,
  Scale,
  Sigma,
  TrendingUp,
  type LucideIcon,
} from "lucide-react"

import type { Course } from "../workspace"

interface Subject {
  readonly icon: LucideIcon
  readonly codes: readonly string[]
  readonly words: RegExp
}

const SUBJECTS: readonly Subject[] = [
  {
    icon: Dna,
    codes: ["BIO", "BIOL", "MCB", "GEN"],
    words: /\b(biolog|cell|genetic|ecolog|anatom)/i,
  },
  { icon: FlaskConical, codes: ["CHEM", "CHM"], words: /\bchemi/i },
  { icon: Atom, codes: ["PHYS", "PHY", "ASTR"], words: /\b(physic|astronom|mechanics)/i },
  {
    icon: Code,
    codes: ["CS", "CSC", "CPSC", "COMP", "CSE", "ECE", "SE"],
    words:
      /\b(comput|algorithm|programm|software|data struct|artificial intel|machine learn)/i,
  },
  {
    icon: Sigma,
    codes: ["MATH", "MAT", "STAT", "STA"],
    words: /\b(math|calculus|algebra|statistic|geometr)/i,
  },
  { icon: Landmark, codes: ["HIST", "HIS", "CLAS"], words: /\b(histor|classics)/i },
  { icon: TrendingUp, codes: ["ECON", "ECO"], words: /\beconom/i },
  {
    icon: Briefcase,
    codes: ["BUS", "BUSN", "MGMT", "ACCT", "FIN", "MKTG"],
    words: /\b(business|accounting|finance|marketing|management)/i,
  },
  {
    icon: Brain,
    codes: ["PSYC", "PSY", "NEUR", "COGS"],
    words: /\b(psycholog|neuro|cognit)/i,
  },
  {
    icon: Scale,
    codes: ["LAW", "POLS", "POL", "PHIL"],
    words: /\b(law|politic|philosoph|ethic)/i,
  },
  {
    icon: Globe,
    codes: ["GEOG", "GEO", "ENVS", "EOSC"],
    words: /\b(geograph|environment|earth|climate)/i,
  },
  {
    icon: HeartPulse,
    codes: ["NURS", "MED", "HLTH", "KIN", "PHAR"],
    words: /\b(nursing|medic|health|kinesiolog|pharma)/i,
  },
  {
    icon: Languages,
    codes: ["SPAN", "FREN", "GERM", "JAPN", "CHIN", "LING", "LANG"],
    words: /\b(spanish|french|german|japanese|chinese|linguist|language)/i,
  },
  {
    icon: BookOpen,
    codes: ["ENGL", "ENG", "LIT", "WRIT"],
    words: /\b(english|literat|writing|poetry)/i,
  },
  {
    icon: Palette,
    codes: ["ART", "ARTS", "DES", "ARCH"],
    words: /\b(arts?\b|design|architect|drawing)/i,
  },
  { icon: Music, codes: ["MUS", "MUSC"], words: /\bmusic/i },
  {
    icon: Drama,
    codes: ["THTR", "THEA", "FILM", "DRAM"],
    words: /\b(theat|film|drama|cinema)/i,
  },
]

export function subjectIcon(course: Course): LucideIcon {
  if (course.isLifeHub) return House
  const prefix =
    course.code
      .trim()
      .split(/[\s\d-]/)[0]
      ?.toUpperCase() ?? ""
  const byCode = SUBJECTS.find((subject) => subject.codes.includes(prefix))
  if (byCode) return byCode.icon
  return (
    SUBJECTS.find((subject) => subject.words.test(course.title))?.icon ?? GraduationCap
  )
}

export function SubjectIcon({ course, size = 14 }: { course: Course; size?: number }) {
  const Icon = subjectIcon(course)
  return <Icon className="sw-subject" size={size} strokeWidth={1.75} aria-hidden />
}
