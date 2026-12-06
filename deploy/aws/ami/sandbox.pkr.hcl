# The org sandbox as an arm64 EC2 image. The build instance compiles
# deploy/sandbox-image/Dockerfile natively, copies what that image holds onto
# its own root disk and installs the boot unit, so an instance started from
# the AMI runs the runner with no image pull. build.sh drives this template
# and tags the finished AMI with the image it was built from.
packer {
  required_plugins {
    amazon = {
      source  = "github.com/hashicorp/amazon"
      version = ">= 1.3.0"
    }
  }
}

variable "region" {
  type = string
}

variable "source_archive" {
  type        = string
  description = "A gzipped tar of the repository (git archive), made by build.sh."
}

variable "image_id_file" {
  type        = string
  description = "Where the build writes the sandbox image's id."
}

variable "build_instance_type" {
  type    = string
  default = "t4g.xlarge"
}

variable "subnet_id" {
  type    = string
  default = ""
}

variable "deployment" {
  type        = string
  description = "The nessa_deployment tag the cell's IAM policy scopes on."
}

source "amazon-ebs" "sandbox" {
  region                    = var.region
  instance_type             = var.build_instance_type
  subnet_id                 = var.subnet_id == "" ? null : var.subnet_id
  ssh_username              = "admin"
  ssh_clear_authorized_keys = true
  ami_name                  = "nessa-sandbox-arm64-${formatdate("YYYYMMDDhhmmss", timestamp())}"
  encrypt_boot              = true
  imds_support              = "v2.0"

  source_ami_filter {
    owners      = ["136693071363"]
    most_recent = true
    filters = {
      name                = "debian-12-arm64-*"
      architecture        = "arm64"
      virtualization-type = "hvm"
      root-device-type    = "ebs"
    }
  }

  metadata_options {
    http_endpoint               = "enabled"
    http_tokens                 = "required"
    http_put_response_hop_limit = 1
  }

  launch_block_device_mappings {
    device_name           = "/dev/xvda"
    volume_size           = 8
    volume_type           = "gp3"
    delete_on_termination = true
  }

  launch_block_device_mappings {
    device_name           = "/dev/sdf"
    volume_size           = 40
    volume_type           = "gp3"
    delete_on_termination = true
    omit_from_artifact    = true
  }

  run_tags = {
    Name             = "nessa-sandbox-ami-build"
    nessa_deployment = var.deployment
  }

  tags = {
    Name             = "nessa-sandbox-arm64"
    nessa_deployment = var.deployment
  }
}

build {
  sources = ["source.amazon-ebs.sandbox"]

  provisioner "file" {
    source      = var.source_archive
    destination = "/tmp/nessa-source.tar.gz"
  }

  provisioner "file" {
    source      = "${path.root}/nessa-sandbox-boot"
    destination = "/tmp/nessa-sandbox-boot"
  }

  provisioner "file" {
    source      = "${path.root}/nessa-sandbox-runner.service"
    destination = "/tmp/nessa-sandbox-runner.service"
  }

  provisioner "shell" {
    script          = "${path.root}/provision.sh"
    execute_command = "sudo -n env {{ .Vars }} sh -eu {{ .Path }}"
  }

  provisioner "file" {
    direction   = "download"
    source      = "/tmp/nessa-image-id"
    destination = var.image_id_file
  }
}
