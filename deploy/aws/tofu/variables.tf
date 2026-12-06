variable "region" {
  type        = string
  description = "The AWS region of the cell."
}

variable "deployment" {
  type        = string
  description = "The deployment id. It is the nessa_deployment tag on every sandbox instance and the scope of the gateway's EC2 permissions."

  validation {
    condition     = can(regex("^[a-z0-9][a-z0-9-]{0,39}$", var.deployment))
    error_message = "A deployment id is lower-case letters, digits and hyphens."
  }
}

variable "cell" {
  type        = string
  description = "The cell id."
}

variable "zone_count" {
  type        = number
  default     = 2
  description = "How many availability zones get a public and a private subnet."
}

variable "vpc_cidr" {
  type    = string
  default = "10.42.0.0/16"
}

variable "public_ingress_cidrs" {
  type        = list(string)
  default     = ["0.0.0.0/0"]
  description = "Who may reach the gateway on 80 and 443."
}

variable "gateway_instance_type" {
  type    = string
  default = "t4g.small"
}

variable "gateway_disk_gib" {
  type    = number
  default = 20
}

variable "nat_instance_type" {
  type    = string
  default = "t4g.nano"
}

variable "database_instance_class" {
  type    = string
  default = "db.t4g.micro"
}

variable "database_storage_gib" {
  type    = number
  default = 20
}

variable "database_multi_az" {
  type    = bool
  default = false
}

variable "database_backup_days" {
  type    = number
  default = 7
}

variable "old_object_version_days" {
  type        = number
  default     = 30
  description = "How long a replaced or deleted blob version is kept."
}

variable "monthly_budget_usd" {
  type        = number
  default     = 0
  description = "A cost alarm at this many dollars a month. 0 makes none."
}

variable "budget_email" {
  type        = string
  default     = ""
  description = "Who the cost alarm writes to."
}
