resource "aws_security_group" "gateway" {
  name        = "${local.name}-gateway"
  description = "The team gateway: the public reaches it on 80 and 443, sandboxes on 443."
  vpc_id      = aws_vpc.cell.id

  egress {
    from_port   = 0
    to_port     = 0
    protocol    = "-1"
    cidr_blocks = ["0.0.0.0/0"]
  }
}

resource "aws_vpc_security_group_ingress_rule" "gateway_public" {
  for_each          = { for pair in setproduct(var.public_ingress_cidrs, [80, 443]) : "${pair[0]}-${pair[1]}" => pair }
  security_group_id = aws_security_group.gateway.id
  description       = "The public origin"
  ip_protocol       = "tcp"
  from_port         = each.value[1]
  to_port           = each.value[1]
  cidr_ipv4         = each.value[0]
}

resource "aws_vpc_security_group_ingress_rule" "gateway_admin" {
  for_each          = toset(var.admin_ingress_cidrs)
  security_group_id = aws_security_group.gateway.id
  description       = "Whoever installs and updates the gateway"
  ip_protocol       = "tcp"
  from_port         = 22
  to_port           = 22
  cidr_ipv4         = each.value
}

resource "aws_vpc_security_group_ingress_rule" "gateway_sandboxes" {
  security_group_id            = aws_security_group.gateway.id
  description                  = "Sandbox runners dial the leader and the model egress"
  ip_protocol                  = "tcp"
  from_port                    = 443
  to_port                      = 443
  referenced_security_group_id = aws_security_group.sandbox.id
}

data "aws_iam_policy_document" "gateway_assume" {
  statement {
    actions = ["sts:AssumeRole"]

    principals {
      type        = "Service"
      identifiers = ["ec2.amazonaws.com"]
    }
  }
}

resource "aws_iam_role" "gateway" {
  name               = "${local.name}-gateway"
  assume_role_policy = data.aws_iam_policy_document.gateway_assume.json
}

data "aws_iam_policy_document" "gateway" {
  statement {
    sid       = "ReadInstancesAndImages"
    actions   = ["ec2:DescribeInstances", "ec2:DescribeImages"]
    resources = ["*"]
  }

  statement {
    sid       = "LaunchTaggedSandboxesFromTheTemplate"
    actions   = ["ec2:RunInstances"]
    resources = ["${local.ec2_arn}:instance/*"]

    condition {
      test     = "StringEquals"
      variable = "aws:RequestTag/nessa_deployment"
      values   = [var.deployment]
    }

    condition {
      test     = "ArnEquals"
      variable = "ec2:LaunchTemplate"
      values   = [aws_launch_template.sandbox.arn]
    }

    condition {
      test     = "StringEquals"
      variable = "ec2:InstanceType"
      values   = var.sandbox_instance_types
    }
  }

  statement {
    sid       = "LaunchTaggedSandboxDisks"
    actions   = ["ec2:RunInstances"]
    resources = ["${local.ec2_arn}:volume/*"]

    condition {
      test     = "StringEquals"
      variable = "aws:RequestTag/nessa_deployment"
      values   = [var.deployment]
    }
  }

  statement {
    sid     = "LaunchOnlyWithTheSandboxNetwork"
    actions = ["ec2:RunInstances"]

    resources = concat(
      [
        "${local.ec2_arn}:network-interface/*",
        "arn:aws:ec2:${var.region}::snapshot/*",
        aws_security_group.sandbox.arn,
        aws_launch_template.sandbox.arn,
      ],
      aws_subnet.private[*].arn,
    )
  }

  statement {
    sid       = "LaunchOnlyThisDeploymentsImages"
    actions   = ["ec2:RunInstances"]
    resources = ["arn:aws:ec2:${var.region}::image/*"]

    condition {
      test     = "StringEquals"
      variable = "ec2:ResourceTag/nessa_deployment"
      values   = [var.deployment]
    }
  }

  statement {
    sid       = "TagOnlyWhatALaunchMakes"
    actions   = ["ec2:CreateTags"]
    resources = ["${local.ec2_arn}:instance/*", "${local.ec2_arn}:volume/*"]

    condition {
      test     = "StringEquals"
      variable = "ec2:CreateAction"
      values   = ["RunInstances"]
    }
  }

  statement {
    sid       = "ChangeOnlyThisDeploymentsSandboxes"
    actions   = ["ec2:StartInstances", "ec2:StopInstances", "ec2:TerminateInstances"]
    resources = ["${local.ec2_arn}:instance/*"]

    condition {
      test     = "StringEquals"
      variable = "ec2:ResourceTag/nessa_deployment"
      values   = [var.deployment]
    }

    condition {
      test     = "StringLike"
      variable = "ec2:ResourceTag/nessa_key"
      values   = ["sbx-*"]
    }
  }

  statement {
    sid       = "ReadAndWriteThisDeploymentsBlobs"
    actions   = ["s3:GetObject", "s3:PutObject", "s3:DeleteObject"]
    resources = ["${aws_s3_bucket.blobs.arn}/d_${var.deployment}/*"]
  }

  statement {
    sid       = "ListThisDeploymentsBlobs"
    actions   = ["s3:ListBucket"]
    resources = [aws_s3_bucket.blobs.arn]

    condition {
      test     = "StringLike"
      variable = "s3:prefix"
      values   = ["d_${var.deployment}/*"]
    }
  }

  statement {
    sid       = "UseTheCellKey"
    actions   = ["kms:Encrypt", "kms:Decrypt", "kms:GenerateDataKey", "kms:DescribeKey"]
    resources = [aws_kms_key.cell.arn]
  }

  statement {
    sid       = "ReadTheDatabasePassword"
    actions   = ["secretsmanager:GetSecretValue"]
    resources = aws_db_instance.store.master_user_secret[*].secret_arn
  }
}

resource "aws_iam_role_policy" "gateway" {
  name   = "gateway"
  role   = aws_iam_role.gateway.id
  policy = data.aws_iam_policy_document.gateway.json
}

resource "aws_iam_instance_profile" "gateway" {
  name = "${local.name}-gateway"
  role = aws_iam_role.gateway.name
}

resource "aws_instance" "gateway" {
  ami                    = data.aws_ami.debian_arm64.id
  instance_type          = var.gateway_instance_type
  subnet_id              = aws_subnet.public[0].id
  vpc_security_group_ids = [aws_security_group.gateway.id]
  iam_instance_profile   = aws_iam_instance_profile.gateway.name
  key_name               = var.admin_key_name

  metadata_options {
    http_endpoint               = "enabled"
    http_tokens                 = "required"
    http_put_response_hop_limit = 1
  }

  root_block_device {
    volume_type = "gp3"
    volume_size = var.gateway_disk_gib
    encrypted   = true
  }

  tags = {
    Name = "${local.name}-gateway"
  }

  lifecycle {
    ignore_changes = [ami]
  }
}

resource "aws_eip" "gateway" {
  domain   = "vpc"
  instance = aws_instance.gateway.id
}
